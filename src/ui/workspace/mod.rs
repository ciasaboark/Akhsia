use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::graphene;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

mod common;
pub(crate) mod page_layout;
pub(crate) mod query_execution_card;
pub(crate) mod table;
pub(crate) mod failed_card;
pub(crate) mod no_data_card;
pub(crate) mod split_panel;
pub(crate) mod zoom_bar;

use self::query_execution_card::build_query_execution_card;
pub(crate) use common::{ReportViewActionState, ReportViewCapabilities};

use super::ShellCommand;
use super::new_report_dialog::unsafe_sql_statement_names;
use crate::app_settings::{TableMinimapMode, TableTextStylePreference};
use crate::formatting::FormatSettings;
use crate::query_execution::QueryExecutionBatchViewModelV1;
use crate::state::{
    AppState, ExecutionErrorAction, ExecutionState, PageLayoutV1, QueryResult, ReportAssetsV1,
    ReportAttachmentsV1, ReportLayout, ReportPreview, ReportSelection,
};
use crate::ui::workspace::page_layout::common::runtime::{
    PageSetRefreshReasonV1, ReportRefreshInvalidationV1, publish_report_refresh_invalidation,
};

/// Returns the shell action capabilities for one report layout.
pub(crate) fn capabilities_for_layout(layout: ReportLayout) -> ReportViewCapabilities {
    match layout {
        ReportLayout::Table => table::CAPABILITIES,
        ReportLayout::Page => page_layout::CAPABILITIES,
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
        .and_then(|report| report.active_query_result())
        .is_some();

    /*
     * Capabilities are static to the renderer, while action availability is
     * dynamic. Keeping the merge here lets table/page modules own their
     * supported feature list without pushing UI-specific capability decisions
     * into the application state model.
     */
    ReportViewActionState {
        can_copy: capabilities.supports_copy && has_loaded_result && state.has_report_selection(),
        can_copy_with_formatting: capabilities.supports_copy_with_formatting
            && has_loaded_result
            && state.has_report_selection(),
        can_cut: capabilities.supports_cut && state.has_report_selection(),
        can_paste: capabilities.supports_paste && state.has_active_report(),
        can_find: capabilities.supports_find && state.has_active_report(),
        can_print: capabilities.supports_print && state.has_active_report(),
        can_undo: state
            .active_report()
            .map(|report| report.can_undo)
            .unwrap_or(false),
        can_redo: state
            .active_report()
            .map(|report| report.can_redo)
            .unwrap_or(false),
        can_select_all: capabilities.supports_select_all && has_loaded_result,
        can_format: capabilities.supports_formatting && state.has_report_selection(),
    }
}

/// Maximum dimension used for in-memory report previews.
const REPORT_PREVIEW_MAX_DIMENSION_PX: i32 = 512;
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

/// Stores one query tab's scroll offsets across a workspace rebuild.
#[derive(Clone, Copy, Debug, Default)]
struct TableViewportSnapshot {
    /// Horizontal scroll offset inside the query table scroller.
    horizontal_value: f64,
    /// Vertical scroll offset inside the query table scroller.
    vertical_value: f64,
}

/// Hosts the active report view and centered execution overlay.
pub(crate) struct WorkspaceHostComponent {
    state: AppState,
    input_sender: relm4::Sender<WorkspaceInput>,
    rendered_report_id: Option<u64>,
    rendered_report_layout: Option<ReportLayout>,
    rendered_formats: Option<FormatSettings>,
    rendered_show_table_minimap: Option<bool>,
    rendered_table_minimap_mode: Option<TableMinimapMode>,
    rendered_table_minimap_show_diff: Option<bool>,
    rendered_table_minimap_diff_sensitivity: Option<f64>,
    rendered_header_style: Option<TableTextStylePreference>,
    rendered_body_style: Option<TableTextStylePreference>,
    /// What the report's own settings put on screen: its title, and each query's name, UUID and
    /// database name. A change rebuilds the view so widgets that show them stay current.
    rendered_report_texts: Option<ReportTexts>,
    /// The count of changes made to the shown report from outside its view, such as by the assistant.
    rendered_outside_revision: u64,
    /// Which static overlay card is on screen. A card that has not changed is left alone, so it
    /// is not rebuilt, and so does not flicker or lose its "Show more" state, on every update.
    rendered_overlay_card: Option<OverlayCardKey>,
    rendered_active_query_index: Option<usize>,
    rendered_query_results: Vec<Option<Arc<QueryResult>>>,
    rendered_query_stack: Option<gtk::Stack>,
    rendered_query_tab_bar: Option<gtk::Box>,
    rendered_table_viewports: Vec<Option<TableViewportSnapshot>>,
    active_report_host: gtk::Box,
    empty_workspace_frame: gtk::Box,
    overlay_box: gtk::Box,
    overlay_progress_row: gtk::Box,
}

/// Defines the messages consumed by the workspace host.
#[derive(Debug)]
pub(crate) enum WorkspaceInput {
    /// Replaces the rendered workspace snapshot with the latest application state.
    SyncState(AppState),
    /// Opens the window that shows the active report's pictures.
    ShowReportAttachments,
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
    /// Selects the active query tab in the current report view.
    SelectQueryTab { report_id: u64, query_index: usize },
    /// Stores a changed concrete page layout for one report.
    PageLayoutChanged {
        report_id: u64,
        page_layout: PageLayoutV1,
    },
    /// Stores a page layout changed from the page set list (a rename, a size, orientation, units
    /// or margins, a new order, a new or deleted page set). Unlike an edit in the page editor,
    /// these are not in any undo history, so the report is marked as having unsaved changes.
    PageSetsEdited {
        report_id: u64,
        page_layout: PageLayoutV1,
    },
    /// Stores changed embedded assets for one page-layout report.
    PageAssetsChanged {
        report_id: u64,
        assets: crate::state::ReportAssetsV1,
    },
    /// Stores changed embedded attachments for one page-layout report.
    PageAttachmentsChanged {
        report_id: u64,
        attachments: crate::state::ReportAttachmentsV1,
    },
    /// Requests undo from the active rendered report view.
    UndoActiveEdit,
    /// Requests redo from the active rendered report view.
    RedoActiveEdit,
    /// Updates app-level undo/redo availability for the active rendered report view.
    PageEditHistoryChanged {
        report_id: u64,
        can_undo: bool,
        can_redo: bool,
        is_dirty: Option<bool>,
    },
    /// Marks the active rendered report view history as saved.
    MarkActiveEditSaved { report_id: u64 },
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
    /// Reports that a table-layout query tab was selected.
    QueryTabSelected { report_id: u64, query_index: usize },
    /// Reports that a page layout changed in the page editor.
    PageLayoutChanged {
        report_id: u64,
        page_layout: PageLayoutV1,
    },
    /// Reports that page sets were changed from the page set list.
    PageSetsEdited {
        report_id: u64,
        page_layout: PageLayoutV1,
    },
    /// Reports that a page-layout report's embedded assets changed.
    PageAssetsChanged {
        report_id: u64,
        assets: crate::state::ReportAssetsV1,
    },
    /// Reports that a page-layout report's embedded attachments changed.
    PageAttachmentsChanged {
        report_id: u64,
        attachments: crate::state::ReportAttachmentsV1,
    },
    /// Updates app-level undo/redo availability for one rendered report.
    PageEditHistoryChanged {
        report_id: u64,
        can_undo: bool,
        can_redo: bool,
        is_dirty: Option<bool>,
    },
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
        overlay_box.set_halign(gtk::Align::Center);
        overlay_box.set_valign(gtk::Align::Center);
        overlay_box.set_margin_top(24);
        overlay_box.set_margin_bottom(24);
        overlay_box.set_margin_start(24);
        overlay_box.set_margin_end(24);
        overlay_box.set_width_request(640);

        let overlay_progress_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        overlay_progress_row.set_halign(gtk::Align::Center);

        overlay_box.append(&overlay_progress_row);
        overlay.add_overlay(&overlay_box);

        let mut model = WorkspaceHostComponent {
            state,
            input_sender: sender.input_sender().clone(),
            rendered_report_id: None,
            rendered_report_layout: None,
            rendered_formats: None,
            rendered_show_table_minimap: None,
            rendered_table_minimap_mode: None,
            rendered_table_minimap_show_diff: None,
            rendered_table_minimap_diff_sensitivity: None,
            rendered_header_style: None,
            rendered_body_style: None,
            rendered_report_texts: None,
            rendered_outside_revision: 0,
            rendered_overlay_card: None,
            rendered_active_query_index: None,
            rendered_query_results: Vec::new(),
            rendered_query_stack: None,
            rendered_query_tab_bar: None,
            rendered_table_viewports: Vec::new(),
            active_report_host,
            empty_workspace_frame,
            overlay_box,
            overlay_progress_row,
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
            WorkspaceInput::ShowReportAttachments => {
                self.show_report_attachments(&sender);
            }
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
            WorkspaceInput::SelectQueryTab {
                report_id,
                query_index,
            } => {
                sender
                    .output(WorkspaceOutput::QueryTabSelected {
                        report_id,
                        query_index,
                    })
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::PageLayoutChanged {
                report_id,
                page_layout,
            } => {
                sender
                    .output(WorkspaceOutput::PageLayoutChanged {
                        report_id,
                        page_layout,
                    })
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::PageSetsEdited {
                report_id,
                page_layout,
            } => {
                sender
                    .output(WorkspaceOutput::PageSetsEdited {
                        report_id,
                        page_layout,
                    })
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::PageAssetsChanged { report_id, assets } => {
                sender
                    .output(WorkspaceOutput::PageAssetsChanged { report_id, assets })
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::PageAttachmentsChanged {
                report_id,
                attachments,
            } => {
                sender
                    .output(WorkspaceOutput::PageAttachmentsChanged {
                        report_id,
                        attachments,
                    })
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::UndoActiveEdit => {
                if let Some((report_id, can_undo, can_redo, is_dirty)) =
                    page_layout::undo_active_page_editor()
                {
                    sender
                        .output(WorkspaceOutput::PageEditHistoryChanged {
                            report_id,
                            can_undo,
                            can_redo,
                            is_dirty: Some(is_dirty),
                        })
                        .expect("shell component should stay alive for workspace lifetime");
                }
            }
            WorkspaceInput::RedoActiveEdit => {
                if let Some((report_id, can_undo, can_redo, is_dirty)) =
                    page_layout::redo_active_page_editor()
                {
                    sender
                        .output(WorkspaceOutput::PageEditHistoryChanged {
                            report_id,
                            can_undo,
                            can_redo,
                            is_dirty: Some(is_dirty),
                        })
                        .expect("shell component should stay alive for workspace lifetime");
                }
            }
            WorkspaceInput::PageEditHistoryChanged {
                report_id,
                can_undo,
                can_redo,
                is_dirty,
            } => {
                sender
                    .output(WorkspaceOutput::PageEditHistoryChanged {
                        report_id,
                        can_undo,
                        can_redo,
                        is_dirty,
                    })
                    .expect("shell component should stay alive for workspace lifetime");
            }
            WorkspaceInput::MarkActiveEditSaved { report_id } => {
                // The widgets of every page set are saved in this version's format now.
                page_layout::clear_page_set_load_warnings(report_id);
                if let Some((report_id, can_undo, can_redo, is_dirty)) =
                    page_layout::mark_active_page_editor_saved(report_id)
                {
                    sender
                        .output(WorkspaceOutput::PageEditHistoryChanged {
                            report_id,
                            can_undo,
                            can_redo,
                            is_dirty: Some(is_dirty),
                        })
                        .expect("shell component should stay alive for workspace lifetime");
                }
            }
        }
    }
}

impl WorkspaceHostComponent {
    /// Opens the report attachments window for the active report. Its changes go back through the workspace, so they
    /// are saved with the report like any other page edit.
    fn show_report_attachments(&self, sender: &ComponentSender<Self>) {
        let Some(report) = self.state.active_report() else {
            return;
        };
        let report_id = report.id;
        let report_file_path = report.file_path().map(Path::to_path_buf);
        let mut embedded_uses: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
        let mut linked: Vec<crate::ui::report_attachments_window::LinkedPicture> = Vec::new();
        if let Some(layout) = report.report.page_layout.as_ref() {
            for object in &layout.objects {
                let crate::state::PageObjectKindV1::ImageFrame(frame) = &object.kind else {
                    continue;
                };
                let page_name = layout
                    .page_definitions
                    .iter()
                    .find(|page| page.id == object.page_id)
                    .map(|page| page.name.clone())
                    .unwrap_or_else(|| object.page_id.clone());
                let used_by = format!("{} on page set {page_name}", object.id);
                match &frame.source {
                    crate::state::ImageSourceV1::Embedded { attachment_hash } => {
                        embedded_uses.entry(attachment_hash.clone()).or_default().push(used_by);
                    }
                    crate::state::ImageSourceV1::Linked { path } => {
                        let label = crate::image_support::get_image_display_path(path, report_file_path.as_deref());
                        match linked.iter_mut().find(|known| known.label == label) {
                            Some(known) => known.used_by.push(used_by),
                            None => linked.push(crate::ui::report_attachments_window::LinkedPicture {
                                source: frame.source.clone(),
                                label,
                                used_by: vec![used_by],
                            }),
                        }
                    }
                }
            }
        }
        let view = crate::ui::report_attachments_window::AttachmentsView {
            attachments: report.report.attachments.clone(),
            embedded_uses,
            linked,
            report_file_path,
        };
        let parent = relm4::main_application().active_window();
        let input_sender = sender.input_sender().clone();
        let on_change: std::rc::Rc<dyn Fn(crate::state::ReportAttachmentsV1)> = std::rc::Rc::new(move |attachments| {
            input_sender.emit(WorkspaceInput::PageAttachmentsChanged { report_id, attachments });
        });
        crate::ui::report_attachments_window::present(parent.as_ref(), view, on_change);
    }

    /// Rebuilds the active workspace presentation from the latest application state.
    fn refresh_view(&mut self) {
        // The alternating row background is a preference; the tables redraw when it changes.
        table::set_alternate_rows(self.state.settings.view.table_layout.alternate_body_background_enabled);
        let active_report = self.state.active_report();
        let has_active_report = active_report.is_some();

        self.active_report_host.set_visible(has_active_report);
        self.empty_workspace_frame.set_visible(!has_active_report);
        self.overlay_box
            .set_visible(active_overlay_visible(&self.state) || active_overlay_is_no_data(&self.state));
        let card_key = overlay_card_key(&self.state);
        let card_unchanged = card_key.is_some() && card_key == self.rendered_overlay_card;
        self.rendered_overlay_card = card_key;
        if !card_unchanged {
            clear_children(&self.overlay_progress_row);
        }
        if card_unchanged {
            // The same card is already showing; rebuilding it would only make it flicker.
        } else if let Some(batch_state) = active_overlay_batch_view_model(&self.state) {
            let input_sender = self.input_sender.clone();
            self.overlay_progress_row
                .append(&build_query_execution_card(batch_state, move || {
                    input_sender.emit(WorkspaceInput::CancelActiveReport)
                }));
        } else if active_overlay_is_error(&self.state) {
            let input_sender = self.input_sender.clone();
            self.overlay_progress_row.append(&failed_card::build_refresh_failed_card(
                failed_card::FailedCardContent {
                    message: overlay_detail(&self.state).to_string(),
                    kind: active_overlay_failure_kind(&self.state),
                    explanation: overlay_explanation(&self.state).map(str::to_string),
                    // Only with earlier data to go back to can the card be closed.
                    has_older_data: self
                        .state
                        .active_report()
                        .is_some_and(|report| report.active_query_result().is_some()),
                },
                {
                    let input_sender = input_sender.clone();
                    move || input_sender.emit(WorkspaceInput::CancelActiveReport)
                },
                {
                    let input_sender = input_sender.clone();
                    move || input_sender.emit(WorkspaceInput::EditQuery)
                },
                move || input_sender.emit(WorkspaceInput::RetryActiveReport),
            ));
        } else if active_overlay_is_no_data(&self.state) {
            // Refresh asks for the prompts when they have not been answered, or starts the fetch.
            let input_sender = self.input_sender.clone();
            self.overlay_progress_row.append(&no_data_card::build_no_data_card(move || {
                input_sender.emit(WorkspaceInput::RetryActiveReport)
            }));
        } else {
            self.overlay_progress_row
                .append(&build_active_overlay_progress_content(&self.state));
        }
        self.overlay_progress_row
            .set_visible(active_overlay_shows_progress(&self.state) || active_overlay_is_no_data(&self.state));

        let Some(active_report) = active_report else {
            self.rendered_report_id = None;
            self.rendered_report_layout = None;
            self.rendered_formats = None;
            self.rendered_show_table_minimap = None;
            self.rendered_table_minimap_mode = None;
            self.rendered_table_minimap_show_diff = None;
            self.rendered_table_minimap_diff_sensitivity = None;
            self.rendered_header_style = None;
            self.rendered_body_style = None;
            self.rendered_report_texts = None;
            self.rendered_active_query_index = None;
            self.rendered_query_results.clear();
            self.rendered_query_stack = None;
            self.rendered_query_tab_bar = None;
            self.rendered_table_viewports.clear();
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
            self.update_rendered_active_query_tab(active_report.active_query_index);
            return;
        }

        let previous_viewports = self.capture_rendered_table_viewports();
        clear_children(&self.active_report_host);
        let query_entries = active_report.report.queries_for_storage();
        let query_names: Vec<String> = query_entries
            .iter()
            .map(|query| query.name.clone())
            .collect();
        let query_uuids: Vec<uuid::Uuid> =
            query_entries.iter().map(|query| query.query_uuid).collect();
        let content = build_active_report_widget(
            active_report.report.layout,
            self.state.view_formats(),
            self.state.view_table_show_minimap(),
            self.state.view_table_minimap_mode(),
            self.state.view_table_minimap_show_diff(),
            self.state.view_table_minimap_diff_sensitivity(),
            &self.state.view_table_header_style(),
            &self.state.view_table_body_style(),
            active_report.id,
            active_report.report.page_layout.as_ref(),
            &active_report.report.assets,
            &active_report.report.attachments,
            active_report.file_path(),
            &query_names,
            &query_uuids,
            &self.state.database_labels(active_report),
            active_report.report.title.as_str(),
            active_report.active_query_index,
            &table_query_views(active_report),
            self.input_sender.clone(),
        );
        self.active_report_host.append(&content.widget);
        self.rendered_report_id = Some(active_report.id);
        self.rendered_report_layout = Some(active_report.report.layout);
        self.rendered_formats = Some(self.state.view_formats().clone());
        self.rendered_show_table_minimap = Some(self.state.view_table_show_minimap());
        self.rendered_table_minimap_mode = Some(self.state.view_table_minimap_mode());
        self.rendered_table_minimap_show_diff = Some(self.state.view_table_minimap_show_diff());
        self.rendered_table_minimap_diff_sensitivity =
            Some(self.state.view_table_minimap_diff_sensitivity());
        self.rendered_header_style = Some(self.state.view_table_header_style());
        self.rendered_body_style = Some(self.state.view_table_body_style());
        self.rendered_report_texts = Some(ReportTexts::of(&self.state, active_report));
        self.rendered_outside_revision = active_report.outside_revision;
        self.rendered_active_query_index = Some(active_report.active_query_index);
        self.rendered_query_results = table_query_result_arcs(active_report);
        self.rendered_query_stack = content.query_stack;
        self.rendered_query_tab_bar = content.query_tab_bar;
        self.rendered_table_viewports = previous_viewports;
        self.restore_rendered_table_viewports();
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

        if self.rendered_formats.as_ref() != Some(self.state.view_formats()) {
            return true;
        }

        if self.rendered_show_table_minimap != Some(self.state.view_table_show_minimap()) {
            return true;
        }

        if self.rendered_table_minimap_mode != Some(self.state.view_table_minimap_mode()) {
            return true;
        }

        if self.rendered_table_minimap_show_diff != Some(self.state.view_table_minimap_show_diff())
        {
            return true;
        }

        if self.rendered_table_minimap_diff_sensitivity
            != Some(self.state.view_table_minimap_diff_sensitivity())
        {
            return true;
        }

        if self.rendered_header_style != Some(self.state.view_table_header_style()) {
            return true;
        }

        if self.rendered_body_style != Some(self.state.view_table_body_style()) {
            return true;
        }

        if self.rendered_report_texts.as_ref() != Some(&ReportTexts::of(&self.state, active_report)) {
            return true;
        }

        if self.rendered_outside_revision != active_report.outside_revision {
            return true;
        }

        // Results arrive one query at a time while a batch runs. The pages are built once, when the batch is done, so
        // that the tables are not rebuilt (and do not take the keyboard) after each query. The results still differ from
        // the rendered ones afterwards, so that rebuild picks up everything.
        if active_overlay_batch_view_model(&self.state).is_some() {
            return false;
        }

        let next_results = table_query_result_arcs(active_report);
        if let Some(changed_query_names) =
            self.changed_query_names_for_query_result_update(active_report, &next_results)
        {
            self.publish_query_result_update_invalidation(active_report, changed_query_names);
            return true;
        }

        false
    }

    /// Publishes a refresh invalidation for query-result updates that changed the active report.
    fn publish_query_result_update_invalidation(
        &self,
        active_report: &crate::state::OpenReportState,
        changed_query_names: Vec<String>,
    ) {
        if changed_query_names.is_empty() {
            return;
        }

        let _ = publish_report_refresh_invalidation(ReportRefreshInvalidationV1 {
            report_id: active_report.id,
            changed_query_names,
            reason: PageSetRefreshReasonV1::QueryResultUpdate,
        });
    }

    /// Returns the query names whose live results changed since the last workspace rebuild.
    fn changed_query_names_for_query_result_update(
        &self,
        active_report: &crate::state::OpenReportState,
        next_results: &[Option<Arc<QueryResult>>],
    ) -> Option<Vec<String>> {
        let query_names: Vec<String> = active_report
            .report
            .queries_for_storage()
            .into_iter()
            .map(|query| query.name)
            .collect();

        changed_query_names_for_query_result_update(
            &query_names,
            &self.rendered_query_results,
            next_results,
        )
    }

    /// Updates the rendered table stack and tab styling without rebuilding child tables.
    fn update_rendered_active_query_tab(&mut self, active_query_index: usize) {
        if self.rendered_active_query_index == Some(active_query_index) {
            return;
        }

        if let Some(stack) = &self.rendered_query_stack {
            stack.set_visible_child_name(&table_query_stack_child_name(active_query_index));
        }

        if let Some(tab_bar) = &self.rendered_query_tab_bar {
            refresh_query_tab_bar_active_state(tab_bar, active_query_index);
        }

        /*
         * Switching stack children should be cheap and should preserve the
         * off-screen child widgets. Capture a preview after the new child is
         * visible so report-switching thumbnails stay accurate.
         */
        self.rendered_active_query_index = Some(active_query_index);
        self.schedule_preview_capture();
    }

    /// Captures scroll offsets from the currently rendered query table stack.
    fn capture_rendered_table_viewports(&self) -> Vec<Option<TableViewportSnapshot>> {
        let Some(stack) = &self.rendered_query_stack else {
            return Vec::new();
        };

        (0..self.rendered_query_results.len())
            .map(|query_index| {
                stack
                    .child_by_name(&table_query_stack_child_name(query_index))
                    .and_then(|child| find_scrolled_window(&child))
                    .map(|scroller| TableViewportSnapshot {
                        horizontal_value: scroller.hadjustment().value(),
                        vertical_value: scroller.vadjustment().value(),
                    })
            })
            .collect()
    }

    /// Restores scroll offsets onto the rebuilt query table stack.
    fn restore_rendered_table_viewports(&self) {
        let Some(stack) = self.rendered_query_stack.clone() else {
            return;
        };
        let snapshots = self.rendered_table_viewports.clone();

        /*
         * Newly-created ColumnView children may not have final adjustment
         * bounds until GTK completes a layout pass. Restoring on idle keeps the
         * requested values from being clamped against incomplete scroll ranges.
         */
        glib::idle_add_local_once(move || {
            for (query_index, snapshot) in snapshots.into_iter().enumerate() {
                let Some(snapshot) = snapshot else {
                    continue;
                };
                let Some(scroller) = stack
                    .child_by_name(&table_query_stack_child_name(query_index))
                    .and_then(|child| find_scrolled_window(&child))
                else {
                    continue;
                };

                set_adjustment_value(&scroller.hadjustment(), snapshot.horizontal_value);
                set_adjustment_value(&scroller.vadjustment(), snapshot.vertical_value);
            }
        });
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
        let native = report_viewport.native()?;
        let renderer = native.renderer()?;
        let paintable = gtk::WidgetPaintable::new(Some(&report_viewport));
        let texture = render_paintable_to_texture(&renderer, &paintable, preview_size)?;

        Some((
            active_report.id,
            ReportPreview {
                texture,
                width: preview_size.width,
                height: preview_size.height,
                captured_at: SystemTime::now(),
            },
        ))
    }
}

/// Stores the result and selection snapshot needed to render one query tab.
struct TableQueryView<'a> {
    /// Structured result data for this query, when it has completed.
    result: Option<&'a QueryResult>,
    /// Table selection state belonging to this query tab.
    selection: &'a [ReportSelection],
}

/// Stores a freshly built active report widget and optional table tab controls.
struct BuiltActiveReportWidget {
    /// Root widget that should be appended into the workspace host.
    widget: gtk::Widget,
    /// Table query stack used for cheap active-tab switching.
    query_stack: Option<gtk::Stack>,
    /// Bottom query tab bar used for cheap active-tab styling.
    query_tab_bar: Option<gtk::Box>,
}

/// Returns table-rendering snapshots for every query tab in an open report.
fn table_query_views(active_report: &crate::state::OpenReportState) -> Vec<TableQueryView<'_>> {
    if active_report.query_states.is_empty() {
        return vec![TableQueryView {
            result: None,
            selection: &[],
        }];
    }

    active_report
        .query_states
        .iter()
        .map(|query_state| TableQueryView {
            result: query_state.current_result.as_deref(),
            selection: query_state.selection.as_slice(),
        })
        .collect()
}

/// Returns result arcs for change detection across every query tab.
fn table_query_result_arcs(
    active_report: &crate::state::OpenReportState,
) -> Vec<Option<Arc<QueryResult>>> {
    if active_report.query_states.is_empty() {
        return vec![None];
    }

    active_report
        .query_states
        .iter()
        .map(|query_state| query_state.current_result.clone())
        .collect()
}

/// Returns the ordered query names whose live result pointers changed.
fn changed_query_names_for_query_result_update(
    query_names: &[String],
    rendered_query_results: &[Option<Arc<QueryResult>>],
    next_results: &[Option<Arc<QueryResult>>],
) -> Option<Vec<String>> {
    if rendered_query_results.len() != next_results.len() {
        return Some(query_names.to_vec());
    }

    let changed_query_names = rendered_query_results
        .iter()
        .zip(next_results.iter())
        .enumerate()
        .filter_map(|(query_index, (existing, next))| match (existing, next) {
            (None, None) => None,
            (Some(_), None) | (None, Some(_)) => query_names.get(query_index).cloned(),
            (Some(existing_result), Some(next_result)) => {
                if Arc::ptr_eq(existing_result, next_result) {
                    None
                } else {
                    query_names.get(query_index).cloned()
                }
            }
        })
        .collect::<Vec<_>>();

    if changed_query_names.is_empty() {
        None
    } else {
        Some(changed_query_names)
    }
}

/// Recursively finds the first scrolled window below a widget.
fn find_scrolled_window(widget: &gtk::Widget) -> Option<gtk::ScrolledWindow> {
    if let Ok(scroller) = widget.clone().downcast::<gtk::ScrolledWindow>() {
        return Some(scroller);
    }

    let mut child = widget.first_child();
    while let Some(current_child) = child {
        child = current_child.next_sibling();
        if let Some(scroller) = find_scrolled_window(&current_child) {
            return Some(scroller);
        }
    }

    None
}

/// Sets one adjustment value while respecting the adjustment's current bounds.
fn set_adjustment_value(adjustment: &gtk::Adjustment, value: f64) {
    /*
     * Adjustment values are constrained by upper - page_size. Clamping here
     * keeps restored scroll positions legal even if the refreshed query has
     * fewer rows/columns than before.
     */
    let max_value = (adjustment.upper() - adjustment.page_size()).max(adjustment.lower());
    adjustment.set_value(value.clamp(adjustment.lower(), max_value));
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

    active_report
        .report
        .queries_for_storage()
        .iter()
        .any(|query| !unsafe_sql_statement_names(&query.sql_variant, &query.query_text).is_empty())
}

/// Returns whether the active report currently wants the centered overlay visible.
fn active_overlay_visible(state: &AppState) -> bool {
    state
        .active_report()
        .map(|report| report.execution_state.shows_overlay())
        .unwrap_or(false)
}

/// Returns whether a table report has nothing to show because the user backed out of the prompt or
/// cancelled the fetch, and nothing is running or has failed. A report that is merely on its way
/// to showing data does not count.
fn active_overlay_is_no_data(state: &AppState) -> bool {
    state.active_report().is_some_and(|report| {
        report.report.layout == ReportLayout::Table
            && report.data_load_stage == crate::state::DataLoadStage::BackedOut
            && !report.execution_state.shows_overlay()
            && report.active_query_result().is_none()
    })
}

/// Returns whether the active overlay should show the progress row.
fn active_overlay_shows_progress(state: &AppState) -> bool {
    matches!(
        state.active_report().map(|report| &report.execution_state),
        Some(ExecutionState::Running { .. } | ExecutionState::Failed { .. })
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

/// Returns whether the overlay headline should remain visible outside the batch card.
fn overlay_headline_visible(state: &AppState) -> bool {
    active_overlay_batch_view_model(state).is_none() && active_overlay_shows_progress(state)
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
    if let Some(batch_state) = active_overlay_batch_view_model(state) {
        return batch_state.headline.clone();
    }

    match state.active_report().map(|report| &report.execution_state) {
        Some(ExecutionState::Running { headline, .. }) => headline.clone(),
        Some(ExecutionState::Failed { headline, .. }) => headline.clone(),
        _ => String::new(),
    }
}

/// Returns the active overlay detail line.
fn overlay_detail(state: &AppState) -> &str {
    if let Some(batch_state) = active_overlay_batch_view_model(state) {
        return batch_state.status_message.as_str();
    }

    match state.active_report().map(|report| &report.execution_state) {
        Some(ExecutionState::Running { detail, .. }) => detail.as_str(),
        Some(ExecutionState::Failed { message, .. }) => message.as_str(),
        _ => "",
    }
}

/// Returns the batch view model shown in the execution overlay, if available.
fn active_overlay_batch_view_model(state: &AppState) -> Option<&QueryExecutionBatchViewModelV1> {
    state
        .active_report()
        .and_then(|report| report.query_execution_batch_state.as_ref())
}

/// Builds the overlay progress body for the current execution state.
fn build_active_overlay_progress_content(state: &AppState) -> gtk::Widget {
    let progress_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    progress_row.set_halign(gtk::Align::Center);

    let spinner = gtk::Spinner::new();
    spinner.set_spinning(active_overlay_shows_spinner_for_legacy_overlay(state));
    progress_row.append(&spinner);

    let detail_label = gtk::Label::new(Some(overlay_detail(state)));
    detail_label.set_wrap(true);
    detail_label.set_justify(gtk::Justification::Left);
    detail_label.set_selectable(true);
    detail_label.set_xalign(0.0);
    detail_label.set_halign(gtk::Align::Start);
    detail_label.set_max_width_chars(100);
    progress_row.append(&detail_label);

    progress_row.upcast()
}

/// Returns the optional explanation shown under one execution error.
fn overlay_explanation(state: &AppState) -> Option<&'static str> {
    if active_overlay_is_error(state) {
        Some("Edit the report to resolve the error, then retry.")
    } else {
        None
    }
}

/// Returns whether the legacy overlay row should show a spinner.
fn active_overlay_shows_spinner_for_legacy_overlay(state: &AppState) -> bool {
    matches!(
        state.active_report().map(|report| &report.execution_state),
        Some(ExecutionState::Running { .. })
    )
}

/// Identifies an overlay card that does not change while it is shown, so it can be kept as it is
/// across updates. Cards with progress that moves are not keyed and are rebuilt each time.
#[derive(Clone, Debug, PartialEq, Eq)]
enum OverlayCardKey {
    /// The failed-fetch card for one error.
    Failed {
        message: String,
        kind: Option<crate::state::FailureKind>,
        has_older_data: bool,
    },
    /// The card shown when the user backed out and there is no data.
    NoData,
}

/// Returns the key of the static card the overlay should show, if it should show one.
fn overlay_card_key(state: &AppState) -> Option<OverlayCardKey> {
    if active_overlay_batch_view_model(state).is_some() {
        return None;
    }
    if active_overlay_is_error(state) {
        return Some(OverlayCardKey::Failed {
            message: overlay_detail(state).to_string(),
            kind: active_overlay_failure_kind(state),
            has_older_data: state
                .active_report()
                .is_some_and(|report| report.active_query_result().is_some()),
        });
    }
    active_overlay_is_no_data(state).then_some(OverlayCardKey::NoData)
}

/// Returns what the active report's failure is known to be, when its source says so.
fn active_overlay_failure_kind(state: &AppState) -> Option<crate::state::FailureKind> {
    match state.active_report().map(|report| &report.execution_state) {
        Some(ExecutionState::Failed { kind, .. }) => *kind,
        _ => None,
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
/// The report texts the workspace shows: the title and, for each query, its name, UUID and the
/// database name a widget shows for it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ReportTexts {
    title: String,
    queries: Vec<(String, uuid::Uuid, Option<String>)>,
}

impl ReportTexts {
    fn of(state: &crate::state::AppState, report: &crate::state::OpenReportState) -> Self {
        let labels = state.database_labels(report);
        Self {
            title: report.report.title.clone(),
            queries: report
                .report
                .queries_for_storage()
                .into_iter()
                .zip(labels)
                .map(|(query, label)| (query.name, query.query_uuid, label))
                .collect(),
        }
    }
}

fn build_active_report_widget(
    layout: ReportLayout,
    formats: &FormatSettings,
    show_table_minimap: bool,
    table_minimap_mode: TableMinimapMode,
    table_minimap_show_diff: bool,
    table_minimap_diff_sensitivity: f64,
    header_style: &TableTextStylePreference,
    body_style: &TableTextStylePreference,
    report_id: u64,
    page_layout: Option<&PageLayoutV1>,
    report_assets: &ReportAssetsV1,
    report_attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    query_names: &[String],
    query_uuids: &[uuid::Uuid],
    database_labels: &[Option<String>],
    report_title: &str,
    active_query_index: usize,
    query_views: &[TableQueryView<'_>],
    input_sender: relm4::Sender<WorkspaceInput>,
) -> BuiltActiveReportWidget {
    match layout {
        ReportLayout::Table => {
            // Every table built next belongs to this report, whose zoom they follow.
            table::begin_report(report_id);
            let query_stack = build_table_query_stack(
                query_views,
                active_query_index,
                formats,
                header_style,
                body_style,
                show_table_minimap,
                table_minimap_mode,
                table_minimap_show_diff,
                table_minimap_diff_sensitivity,
                input_sender.clone(),
            );
            build_table_query_tab_widget(
                query_stack.clone().upcast(),
                Some(query_stack),
                report_title,
                report_id,
                query_names,
                active_query_index,
                input_sender,
            )
        }
        /*
         * The page renderer is intentionally stubbed for now so reports can
         * persist the preference before the print-oriented renderer lands.
         */
        ReportLayout::Page => BuiltActiveReportWidget {
            widget: page_layout::build_page_layout_widget(
                report_id,
                page_layout,
                report_assets,
                report_attachments,
                report_file_path,
                report_title,
                query_names,
                query_uuids,
                database_labels,
                &query_views
                    .iter()
                    .map(|query_view| query_view.result)
                    .collect::<Vec<_>>(),
                input_sender,
            ),
            query_stack: None,
            query_tab_bar: None,
        },
    }
}

/// Builds a table-view stack containing one rendered child per report query.
fn build_table_query_stack(
    query_views: &[TableQueryView<'_>],
    active_query_index: usize,
    formats: &FormatSettings,
    header_style: &TableTextStylePreference,
    body_style: &TableTextStylePreference,
    show_table_minimap: bool,
    table_minimap_mode: TableMinimapMode,
    table_minimap_show_diff: bool,
    table_minimap_diff_sensitivity: f64,
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::Stack {
    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let views = if query_views.is_empty() {
        vec![TableQueryView {
            result: None,
            selection: &[],
        }]
    } else {
        query_views
            .iter()
            .map(|view| TableQueryView {
                result: view.result,
                selection: view.selection,
            })
            .collect()
    };

    for (query_index, query_view) in views.iter().enumerate() {
        let child_name = table_query_stack_child_name(query_index);
        let child = match query_view.result {
            Some(query_result) => table::build_result_widget(
                query_result,
                formats,
                header_style,
                body_style,
                show_table_minimap,
                table_minimap_mode,
                table_minimap_show_diff,
                table_minimap_diff_sensitivity,
                query_view.selection,
                input_sender.clone(),
            ),
            // The "no data" card covers the table, so there is nothing to build here.
            None => gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(),
        };
        stack.add_named(&child, Some(&child_name));
    }

    let visible_child_name = table_query_stack_child_name(active_query_index.min(views.len() - 1));
    stack.set_visible_child_name(&visible_child_name);
    stack
}

/// Returns the stable child name used by the table query stack.
fn table_query_stack_child_name(query_index: usize) -> String {
    format!("query-{query_index}")
}

/// Wraps the active table query view with the bottom query tab strip.
fn build_table_query_tab_widget(
    content: gtk::Widget,
    query_stack: Option<gtk::Stack>,
    report_title: &str,
    report_id: u64,
    query_names: &[String],
    active_query_index: usize,
    input_sender: relm4::Sender<WorkspaceInput>,
) -> BuiltActiveReportWidget {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);
    content.set_vexpand(true);
    root.append(&table::build_toolbar(report_title));
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    root.append(&content);

    let tab_sender = input_sender.clone();
    let tab_bar = table::build_query_tab_bar(query_names, active_query_index, move |query_index| {
        tab_sender.emit(WorkspaceInput::SelectQueryTab {
            report_id,
            query_index,
        });
    });
    root.append(&tab_bar);
    BuiltActiveReportWidget {
        widget: root.upcast(),
        query_stack,
        query_tab_bar: Some(tab_bar),
    }
}

/// Refreshes which tab is shown as the selected one.
fn refresh_query_tab_bar_active_state(tab_bar: &gtk::Box, active_query_index: usize) {
    table::select_query_tab(tab_bar, active_query_index);
}

/// The artwork for the Add Connection tile of the landing screen.
const ADD_CONNECTION_ARTWORK: &[u8] = include_bytes!("../../../assets/database-new.png");
/// The artwork for the Create Report tile of the landing screen.
const NEW_REPORT_ARTWORK: &[u8] = include_bytes!("../../../assets/new-report.png");
/// The artwork for the Open Report tile of the landing screen.
const OPEN_REPORT_ARTWORK: &[u8] = include_bytes!("../../../assets/open-file.png");
/// How large the artwork is shown on a landing tile, in pixels.
const EMPTY_WORKSPACE_ARTWORK_SIZE_PX: i32 = 128;
/// The width of a landing tile, in pixels: the 220 px of a 2:3 tile, made 15% wider.
const EMPTY_WORKSPACE_TILE_WIDTH_PX: i32 = 253;
/// The height of a landing tile, in pixels.
const EMPTY_WORKSPACE_TILE_HEIGHT_PX: i32 = 330;
/// The space between the tiles, and between the welcome card and the tiles, in pixels.
const EMPTY_WORKSPACE_SPACING_PX: i32 = 24;
/// How large the app icon is shown on the welcome card, in pixels.
const WELCOME_ICON_SIZE_PX: i32 = 144;
/// The introduction on the welcome card.
const WELCOME_INTRO: &str =
    "Akhsia turns your database queries into printable reports. Connect to a database, write a query, \
     then lay out the pages.";
/// Whether the Add Connection tile is shown to everyone. It is meant to be shown only to a user who
/// has no connection defined; it stays on while the tile is being designed.
const ALWAYS_SHOW_ADD_CONNECTION_TILE: bool = true;

/// Builds the landing screen: a welcome card over three tall tiles (Add Connection, Create Report
/// and Open Report), all of it centered in the workspace both ways.
fn build_empty_workspace_frame(input_sender: relm4::Sender<WorkspaceInput>) -> gtk::Box {
    let group = gtk::Box::new(gtk::Orientation::Vertical, EMPTY_WORKSPACE_SPACING_PX);
    group.set_halign(gtk::Align::Center);
    group.set_valign(gtk::Align::Center);
    group.set_hexpand(true);
    group.set_vexpand(true);

    let tiles = gtk::Box::new(gtk::Orientation::Horizontal, EMPTY_WORKSPACE_SPACING_PX);
    tiles.set_halign(gtk::Align::Center);
    if ALWAYS_SHOW_ADD_CONNECTION_TILE {
        tiles.append(&build_empty_workspace_action(
            "Add Connection",
            "Connect to the database your reports will read from.",
            ADD_CONNECTION_ARTWORK,
            input_sender.clone(),
            ShellCommand::ManageConnections,
        ));
    }
    tiles.append(&build_empty_workspace_action(
        "Create Report",
        "Create a new report by entering in a SQL query.",
        NEW_REPORT_ARTWORK,
        input_sender.clone(),
        ShellCommand::New,
    ));
    tiles.append(&build_empty_workspace_action(
        "Open Report",
        "Open an existing report.",
        OPEN_REPORT_ARTWORK,
        input_sender,
        ShellCommand::Open,
    ));

    // The welcome card is as wide as the tiles beneath it.
    let tile_count = if ALWAYS_SHOW_ADD_CONNECTION_TILE { 3 } else { 2 };
    let width = tile_count * EMPTY_WORKSPACE_TILE_WIDTH_PX + (tile_count - 1) * EMPTY_WORKSPACE_SPACING_PX;
    group.append(&build_welcome_card(width));
    group.append(&tiles);
    group
}

/// Builds the wide card above the tiles: the app icon, a divider, and the welcome text with the
/// version and an introduction.
fn build_welcome_card(width: i32) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    card.add_css_class("card");
    card.set_halign(gtk::Align::Center);
    card.set_size_request(width, -1);

    let icon = crate::ui::icon_dialog::artwork_image(crate::ui::about_window::app_icon_bytes());
    icon.set_pixel_size(WELCOME_ICON_SIZE_PX);
    icon.set_margin_top(20);
    icon.set_margin_bottom(20);
    icon.set_margin_start(28);
    card.append(&icon);
    card.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    let text = gtk::Box::new(gtk::Orientation::Vertical, 6);
    text.set_valign(gtk::Align::Center);
    text.set_hexpand(true);
    text.set_margin_top(20);
    text.set_margin_bottom(20);
    text.set_margin_end(28);
    let title = gtk::Label::new(Some("Welcome to Akhsia"));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    let version = gtk::Label::new(Some(&format!("Version {}", env!("CARGO_PKG_VERSION"))));
    version.add_css_class("caption");
    version.add_css_class("dim-label");
    version.set_xalign(0.0);
    let intro = gtk::Label::new(Some(WELCOME_INTRO));
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    intro.set_max_width_chars(48);
    intro.set_margin_top(6);
    text.append(&title);
    text.append(&version);
    text.append(&intro);
    card.append(&text);
    card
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
        label.akh-landing-description {
            font-weight: normal;
        }

        box.workspace-unsafe-report {
            background-image: none;
            /* Retain the theme's contrast while marking unsafe reports. */
            background-color: mix(@theme_bg_color, @error_color, 0.12);
            color: @theme_fg_color;
        }

        drawingarea.table-minimap {
            background-image: none;
            background-color: @theme_bg_color;
            box-shadow: 0 4px 14px alpha(black, 0.18);
        }

        box.table-query-tab-bar {
            padding: 0;
            border-top: 1px solid alpha(@theme_fg_color, 0.16);
            background-color: @theme_bg_color;
        }

        /* Shading over the ends of a tab strip that has tabs beyond them. */
        box.akh-tab-fade {
            opacity: 0;
            transition: opacity 150ms ease-out;
        }

        box.akh-tab-fade.shown {
            opacity: 1;
        }

        box.akh-tab-fade.left {
            background-image: linear-gradient(to right, alpha(@theme_fg_color, 0.18), alpha(@theme_fg_color, 0));
        }

        box.akh-tab-fade.right {
            background-image: linear-gradient(to left, alpha(@theme_fg_color, 0.18), alpha(@theme_fg_color, 0));
        }

        box.page-layout-root,
        box.page-layout-workspace {
            background-image: none;
            background-color: alpha(@theme_fg_color, 0.035);
        }

        box.page-layout-sidebar {
            border-right: 1px solid alpha(@theme_fg_color, 0.12);
            background-image: none;
            background-color: @theme_bg_color;
        }

        box.page-layout-header {
            padding: 8px 12px;
            border-bottom: 1px solid alpha(@theme_fg_color, 0.12);
            background-image: none;
            background-color: @theme_bg_color;
        }

        button.page-layout-breadcrumb {
            font-weight: 700;
        }

        /* The theme's card colour is translucent in dark mode; overlays sit over content. */
        frame.akh-overlay-card {
            background-color: @popover_bg_color;
            background-image: none;
        }

        /* Drawn controls read the system accent color from the color of a widget with this class. */
        .akh-accent-swatch {
            color: @accent_color;
        }

        flowboxchild {
            padding: 0;
            margin: 0;
            background: none;
            background-color: transparent;
            outline: none;
        }

        flowboxchild:hover,
        flowboxchild:selected {
            background: none;
            background-color: transparent;
        }

        box.page-set-card:hover {
            background-color: alpha(@accent_color, 0.06);
        }

        box.page-set-card {
            padding: 0;
            min-width: 210px;
            border-radius: 8px;
            border: none;
            background-image: none;
            background-color: @theme_bg_color;
        }

        box.page-set-card.page-set-card-selected {
            background-color: alpha(@accent_color, 0.10);
            box-shadow: inset 0 0 0 2px alpha(@accent_color, 0.9);
        }

        button.page-set-corner-action {
            min-width: 28px;
            min-height: 28px;
            padding: 0;
            border-radius: 999px;
            background-image: none;
            background-color: @theme_bg_color;
            box-shadow: 0 2px 8px alpha(black, 0.24);
        }

        button.page-set-corner-action.destructive-action {
            color: @error_color;
        }

        box.page-set-thumbnail-placeholder {
            background-color: white;
            border: 1px solid alpha(black, 0.18);
            box-shadow: 0 1px 3px alpha(black, 0.2);
        }

        drawingarea.page-layout-thumbnail {
            background-image: none;
            background-color: transparent;
        }

        drawingarea.page-layout-editor-page {
            background-image: none;
            background-color: transparent;
        }

        box.page-layout-editor-sidebar {
            border-left: 1px solid alpha(@theme_fg_color, 0.12);
            background-image: none;
            background-color: @theme_bg_color;
        }

        box.page-layout-widget-tree {
            background-image: none;
            background-color: @theme_bg_color;
        }

        button.page-layout-tree-icon,
        menubutton.page-layout-tree-icon {
            min-width: 28px;
            min-height: 28px;
            padding: 0;
            border: none;
            border-radius: 6px;
            background-image: none;
            background-color: transparent;
            box-shadow: none;
        }

        button.page-layout-tree-icon:hover,
        menubutton.page-layout-tree-icon:hover {
            background-color: alpha(@accent_color, 0.10);
        }

        button.page-layout-tree-row {
            min-height: 28px;
            padding: 0;
            border-radius: 0;
            background-image: none;
            background-color: transparent;
            border: none;
            box-shadow: none;
        }

        button.page-layout-tree-row:hover {
            background-color: alpha(@accent_color, 0.08);
        }

        button.page-layout-tree-row.page-layout-tree-row-hover {
            background-color: alpha(@accent_color, 0.08);
        }

        button.page-layout-tree-row.page-layout-tree-row-selected {
            background-color: alpha(@accent_color, 0.18);
        }

        button.page-layout-tree-row.page-layout-tree-row-selected.page-layout-tree-row-hover {
            background-color: alpha(@accent_color, 0.22);
        }

        button.page-layout-tree-row.page-layout-tree-row-selected label.page-layout-tree-row-label {
            color: @theme_fg_color;
        }

        label.page-layout-tree-row-label {
            padding: 4px 8px;
        }

        label.page-layout-tree-branch {
            padding: 0;
            color: alpha(@theme_fg_color, 0.35);
            font-family: monospace;
        }

        label.page-layout-validation-error {
            color: @error_color;
        }

        /* A side panel, not a card: it fills the height of the view and sits flush against the edge
           of the window; the divider beside it is the only border. */
        box.page-layout-side-panel {
            background-color: @window_bg_color;
        }
        ",
    );
    gtk::style_context_add_provider_for_display(
        display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Builds one tile of the landing screen: the picture, the title and a line of description, all
/// of it one button.
fn build_empty_workspace_action(
    title: &str,
    description: &str,
    artwork: &'static [u8],
    input_sender: relm4::Sender<WorkspaceInput>,
    command: ShellCommand,
) -> gtk::Button {
    let button = gtk::Button::new();
    // A card-shaped button, so the whole tile highlights under the pointer.
    button.add_css_class("card");
    button.set_focus_on_click(true);
    button.set_size_request(EMPTY_WORKSPACE_TILE_WIDTH_PX, EMPTY_WORKSPACE_TILE_HEIGHT_PX);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    content.set_margin_top(40);
    content.set_margin_bottom(20);
    content.set_margin_start(16);
    content.set_margin_end(16);
    // The picture and title start at the same height on every tile, whatever the description's length.
    content.set_valign(gtk::Align::Start);

    let title_label = gtk::Label::new(Some(title));
    title_label.set_xalign(0.5);
    title_label.add_css_class("title-3");

    // The description is ordinary text, lighter than the title.
    let description_label = gtk::Label::new(Some(description));
    description_label.set_xalign(0.5);
    description_label.set_justify(gtk::Justification::Center);
    description_label.set_wrap(true);
    description_label.set_max_width_chars(22);
    description_label.add_css_class("dim-label");
    description_label.add_css_class("akh-landing-description");

    let icon = crate::ui::icon_dialog::artwork_image(artwork);
    icon.set_pixel_size(EMPTY_WORKSPACE_ARTWORK_SIZE_PX);
    icon.set_halign(gtk::Align::Center);
    icon.set_valign(gtk::Align::Center);
    content.append(&icon);
    content.append(&title_label);
    content.append(&description_label);
    button.set_child(Some(&content));
    button.connect_clicked(move |_| {
        input_sender.emit(WorkspaceInput::TriggerCommand(command.clone()));
    });
    button
}

#[cfg(test)]
mod tests {
    fn collect_images(widget: &gtk::Widget, found: &mut Vec<gtk::Image>) {
        if let Some(image) = widget.downcast_ref::<gtk::Image>() {
            found.push(image.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            collect_images(&current, found);
            child = current.next_sibling();
        }
    }

    fn collect_buttons(widget: &gtk::Widget, found: &mut Vec<gtk::Button>) {
        if let Some(button) = widget.downcast_ref::<gtk::Button>() {
            found.push(button.clone());
            return;
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            collect_buttons(&current, found);
            child = current.next_sibling();
        }
    }

    fn collect_tile_texts(widget: &gtk::Widget, found: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            found.push(label.text().to_string());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            collect_tile_texts(&current, found);
            child = current.next_sibling();
        }
    }

    /// The pictures on the landing screen: the app icon on the welcome card, then one per tile.
    #[gtk::test]
    fn the_landing_screen_shows_the_app_icon_and_a_picture_on_each_tile() {
        let (sender, _receiver) = relm4::channel::<super::WorkspaceInput>();
        let group = super::build_empty_workspace_frame(sender);
        let mut found = Vec::new();
        collect_images(group.upcast_ref(), &mut found);
        assert_eq!(found.len(), 4);
        for (index, name) in ["app icon", "Add Connection", "Create Report", "Open Report"].iter().enumerate() {
            assert!(found[index].paintable().is_some(), "the {name} artwork decodes and is shown");
        }
    }

    /// The welcome card says welcome, gives the version, and introduces the application.
    #[gtk::test]
    fn the_welcome_card_has_the_title_the_version_and_the_introduction() {
        let (sender, _receiver) = relm4::channel::<super::WorkspaceInput>();
        let group = super::build_empty_workspace_frame(sender);
        let card = group.first_child().expect("the welcome card comes first");
        let mut text = Vec::new();
        collect_tile_texts(&card, &mut text);
        assert_eq!(text[0], "Welcome to Akhsia");
        assert_eq!(text[1], format!("Version {}", env!("CARGO_PKG_VERSION")));
        assert!(text[2].starts_with("Akhsia turns your database queries into printable reports."));
        let mut buttons = Vec::new();
        collect_buttons(&card, &mut buttons);
        assert!(buttons.is_empty(), "the welcome card is not a button");
    }

    /// The tiles are tall card-shaped buttons of one size, in this order, centered both ways.
    #[gtk::test]
    fn the_landing_screen_is_a_welcome_card_over_three_tall_tiles_centered_in_the_workspace() {
        let (sender, _receiver) = relm4::channel::<super::WorkspaceInput>();
        let group = super::build_empty_workspace_frame(sender);
        assert_eq!((group.halign(), group.valign()), (gtk::Align::Center, gtk::Align::Center));
        assert!(group.hexpands() && group.vexpands(), "it gets the room to center in");

        let mut buttons = Vec::new();
        collect_buttons(group.upcast_ref(), &mut buttons);
        assert_eq!(buttons.len(), 3);
        let mut titles = Vec::new();
        for button in &buttons {
            assert!(button.has_css_class("card"));
            let (width, height) = button.size_request();
            assert_eq!((width, height), (super::EMPTY_WORKSPACE_TILE_WIDTH_PX, super::EMPTY_WORKSPACE_TILE_HEIGHT_PX));
            assert!(height > width, "a tile is taller than it is wide");
            let mut text = Vec::new();
            collect_tile_texts(button.upcast_ref(), &mut text);
            titles.push(text[0].clone());
        }
        assert_eq!(titles, ["Add Connection", "Create Report", "Open Report"]);

        // The welcome card is as wide as the three tiles and the gaps between them.
        let card = group.first_child().expect("the welcome card");
        let tile_width = buttons[0].size_request().0;
        let expected = 3 * tile_width + 2 * super::EMPTY_WORKSPACE_SPACING_PX;
        assert_eq!(card.downcast_ref::<gtk::Box>().unwrap().size_request().0, expected);
    }

    use std::sync::Arc;

    use relm4::gtk;
    use relm4::gtk::prelude::*;

    use super::{
        PreviewDimensions, changed_query_names_for_query_result_update, overlay_detail,
        overlay_headline, overlay_headline_visible, scaled_preview_dimensions,
    };
    use crate::query_execution::{
        QueryExecutionBatchViewModelV1, QueryExecutionConnectionSectionV1,
        QueryExecutionConnectionStatusV1, QueryExecutionQueryRowV1, QueryExecutionQueryStatusV1,
    };
    use crate::state::{
        AppState, ExecutionErrorAction, ExecutionState, OpenReportState, QueryPart, QueryResult,
        ReportAssetsV1, ReportAttachmentsV1, ReportDefinition, ReportLayout, ReportQuery,
        ResultColumn,
    };

    /// Builds one open report with a batch execution state for overlay assertions.
    fn app_state_with_batch_overlay() -> AppState {
        let report = ReportDefinition {
            title: String::from("Workspace Test"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: Some(String::from("Production DB")),
            queries: vec![ReportQuery::default_from_legacy(
                String::from("Generic SQL"),
                String::from("select 1"),
                QueryPart::from_query_text(String::from("select 1")),
                Some(String::from("Production DB")),
            )],
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        let mut open_report = OpenReportState::new(
            1,
            report,
            Some(String::from("Production DB")),
            None,
            None,
            false,
            std::collections::HashMap::new(),
        );
        open_report.execution_state = ExecutionState::Running {
            headline: String::from("Fetching Data"),
            detail: String::from("Preparing query batch"),
        };
        open_report.query_execution_batch_state = Some(QueryExecutionBatchViewModelV1 {
            execution_token: 7,
            headline: String::from("Fetching Data"),
            status_message: String::from("Preparing query batch"),
            connection_sections: vec![QueryExecutionConnectionSectionV1 {
                connection_name: String::from("Production DB"),
                status_text: String::from("Connecting to warehouse"),
                status: QueryExecutionConnectionStatusV1::Opening,
            }],
            query_rows: vec![QueryExecutionQueryRowV1 {
                connection_name: String::from("Production DB"),
                query_name: String::from("sales_report"),
                status: QueryExecutionQueryStatusV1::Queued,
            }],
        });

        let mut state = AppState::default();
        state.loaded_reports.push(open_report);
        state.active_report_id = Some(1);
        state
    }

    /// Builds one open report with a failed execution state for overlay assertions.
    fn app_state_with_failed_overlay() -> AppState {
        let report = ReportDefinition {
            title: String::from("Workspace Test"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: Some(String::from("Production DB")),
            queries: vec![ReportQuery::default_from_legacy(
                String::from("Generic SQL"),
                String::from("select 1"),
                QueryPart::from_query_text(String::from("select 1")),
                Some(String::from("Production DB")),
            )],
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        let mut open_report = OpenReportState::new(
            1,
            report,
            Some(String::from("Production DB")),
            None,
            None,
            false,
            std::collections::HashMap::new(),
        );
        open_report.execution_state = ExecutionState::Failed {
            headline: String::from("Prompt Error"),
            message: String::from("Query \"select 1\": Missing prompt value."),
            actions: vec![
                ExecutionErrorAction::EditQuery,
                ExecutionErrorAction::ManagePrompts,
            ],
            kind: None,
        };

        let mut state = AppState::default();
        state.loaded_reports.push(open_report);
        state.active_report_id = Some(1);
        state
    }

    #[test]
    fn the_no_data_card_is_due_only_after_the_user_backed_out() {
        use crate::state::DataLoadStage;
        let mut state = app_state_with_failed_overlay();
        state.loaded_reports[0].execution_state = ExecutionState::Idle;
        for stage in [
            DataLoadStage::NotStarted,
            DataLoadStage::Checking,
            DataLoadStage::PromptShowing,
            DataLoadStage::Fetching,
        ] {
            state.loaded_reports[0].data_load_stage = stage;
            assert!(!super::active_overlay_is_no_data(&state), "{stage:?} is on the way to showing data");
        }
        state.loaded_reports[0].data_load_stage = DataLoadStage::BackedOut;
        assert!(super::active_overlay_is_no_data(&state), "backed out with no data");

        // A fetch that is running or has failed has its own card.
        state.loaded_reports[0].execution_state = ExecutionState::Running {
            headline: String::new(),
            detail: String::new(),
        };
        assert!(!super::active_overlay_is_no_data(&state));
        // A report that starts out is not backed out.
        assert_eq!(DataLoadStage::default(), DataLoadStage::NotStarted);
    }

    /// Collects label text from one widget tree for overlay-card assertions.
    fn collect_label_texts(widget: &gtk::Widget, labels: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            labels.push(label.text().to_string());
        }

        let mut child = widget.first_child();
        while let Some(current_child) = child {
            collect_label_texts(&current_child, labels);
            child = current_child.next_sibling();
        }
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

    /// Confirms query-result pointer changes are tracked in query order.
    #[test]
    fn query_result_updates_return_changed_query_names_in_order() {
        let query_names = vec!["Sales".to_string(), "Inventory".to_string()];
        let existing = Arc::new(QueryResult {
            columns: vec![ResultColumn::new("amount".to_string(), None)],
            rows: Vec::new(),
            row_count: 0,
        });
        let next = Arc::new(QueryResult {
            columns: vec![ResultColumn::new("amount".to_string(), None)],
            rows: Vec::new(),
            row_count: 0,
        });

        let changed = changed_query_names_for_query_result_update(
            &query_names,
            &[Some(existing.clone()), None],
            &[Some(next), None],
        )
        .expect("Query-result pointer updates should be reported.");

        assert_eq!(changed, vec!["Sales".to_string()]);
    }

    /// Confirms unchanged query-result pointers do not trigger refresh work.
    #[test]
    fn query_result_updates_skip_unchanged_inputs() {
        let query_names = vec!["Sales".to_string()];
        let result = Arc::new(QueryResult {
            columns: vec![ResultColumn::new("amount".to_string(), None)],
            rows: Vec::new(),
            row_count: 0,
        });

        assert!(
            changed_query_names_for_query_result_update(
                &query_names,
                &[Some(result.clone())],
                &[Some(result)],
            )
            .is_none(),
            "Reusing the same query-result pointer should not retrigger the invalidation hook."
        );
    }

    /// Confirms the overlay body swaps to the batch card when a batch view model is present.
    #[test]
    fn active_overlay_progress_content_uses_batch_card_when_batch_state_is_present() {
        /*
         * The workspace overlay now pulls its status headline and detail text
         * from the batch view model rather than the old single-query detail
         * string. That keeps the visible popup state aligned with the new
         * multi-query execution flow without requiring GTK in this test.
         */
        let state = app_state_with_batch_overlay();

        assert!(
            !overlay_headline_visible(&state),
            "The batch overlay headline should be hidden because the batch card renders the visible title."
        );
        assert!(
            overlay_headline(&state) == "Fetching Data",
            "The overlay headline helper should read from the batch view model."
        );
        assert!(
            overlay_detail(&state) == "Preparing query batch",
            "The overlay detail helper should read the batch status message."
        );
        assert!(
            super::active_overlay_shows_progress(&state),
            "The execution overlay should still be considered visible while the batch is active."
        );
    }

    #[test]
    fn a_static_overlay_card_has_a_key_so_it_is_not_rebuilt_while_nothing_changed() {
        let mut state = app_state_with_failed_overlay();
        let first = super::overlay_card_key(&state);
        assert!(matches!(first, Some(super::OverlayCardKey::Failed { .. })));
        // The same failure on a later update gives the same key, so the card is left alone.
        assert_eq!(first, super::overlay_card_key(&state));

        // A different message, or a failure that now has older data to go back to, is a new card.
        if let ExecutionState::Failed { message, .. } = &mut state.loaded_reports[0].execution_state {
            message.push_str(" again");
        }
        assert_ne!(first, super::overlay_card_key(&state));

        // A running fetch has moving progress, so it has no key and is rebuilt on each update.
        state.loaded_reports[0].execution_state = ExecutionState::Running {
            headline: String::new(),
            detail: String::new(),
        };
        assert_eq!(super::overlay_card_key(&state), None);
    }

    /// Collects the labels of the buttons in one widget tree.
    fn collect_button_labels(widget: &gtk::Widget, labels: &mut Vec<String>) {
        if let Some(button) = widget.downcast_ref::<gtk::Button>() {
            labels.push(
                button
                    .label()
                    .map(|label| label.to_string())
                    .or_else(|| button.icon_name().map(|name| name.to_string()))
                    .unwrap_or_default(),
            );
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            collect_button_labels(&current, labels);
            child = current.next_sibling();
        }
    }

    /// Confirms the failed card has Edit Report and Retry, never Cancel, and a close button only
    /// when older data is on screen.
    #[gtk::test]
    fn the_failed_card_offers_a_close_button_only_with_older_data() {
        let buttons = |has_older_data: bool| {
            let card = super::failed_card::build_refresh_failed_card(
                super::failed_card::FailedCardContent {
                    message: String::from("boom"),
                    kind: None,
                    explanation: None,
                    has_older_data,
                },
                || {},
                || {},
                || {},
            );
            let mut labels = Vec::new();
            collect_button_labels(card.upcast_ref::<gtk::Widget>(), &mut labels);
            labels
        };
        let without = buttons(false);
        assert!(without.contains(&"Edit Report".to_string()) && without.contains(&"Retry".to_string()));
        assert!(!without.contains(&"Cancel".to_string()));
        assert!(!without.contains(&"window-close-symbolic".to_string()), "nothing to go back to");
        assert!(buttons(true).contains(&"window-close-symbolic".to_string()));
    }

    /// Confirms the overlay body swaps to the error card when execution fails.
    #[gtk::test]
    fn active_overlay_progress_content_uses_error_card_when_execution_fails() {
        let state = app_state_with_failed_overlay();
        let widget = super::failed_card::build_refresh_failed_card(
            super::failed_card::FailedCardContent {
                message: overlay_detail(&state).to_string(),
                kind: None,
                explanation: Some("Edit the report to resolve the error, then retry.".to_string()),
                has_older_data: false,
            },
            || {},
            || {},
            || {},
        );
        let mut labels = Vec::new();
        collect_label_texts(widget.upcast_ref::<gtk::Widget>(), &mut labels);

        assert!(
            labels
                .iter()
                .any(|label| label == "Query \"select 1\": Missing prompt value."),
            "The error card should show the current failure detail text."
        );
        assert!(
            labels.iter().any(|label| label.contains("Edit the report")),
            "The error card should show the guidance text that explains how to recover from the failure."
        );
        assert!(
            super::active_overlay_is_error(&state),
            "The overlay should still be marked as an error state while the failure card is visible."
        );
    }
}
