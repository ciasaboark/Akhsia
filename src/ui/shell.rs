use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::state::{AppState, PageLayoutV1, ReportPreview, ReportSelection};

use super::{
    FormatToolbarComponent, FormatToolbarInput, MainToolbarComponent, MainToolbarInput,
    MenuBarComponent, MenuBarInput, MenuBarOutput, MenuBarState, ShellCommand, StatusBarComponent,
    StatusBarInput, StatusBarOutput, WorkspaceHostComponent, WorkspaceInput, WorkspaceOutput,
};

/// Renders the main desktop shell and coordinates its nested UI components.
pub(crate) struct ShellComponent {
    state: AppState,
    menu_bar: Controller<MenuBarComponent>,
    main_toolbar: Controller<MainToolbarComponent>,
    format_toolbar: Controller<FormatToolbarComponent>,
    workspace: Controller<WorkspaceHostComponent>,
    status_bar: Controller<StatusBarComponent>,
}

/// Defines the messages handled internally by the shell component.
#[derive(Debug)]
pub(crate) enum ShellInput {
    /// Replaces the shell snapshot with the latest application state.
    SyncState(AppState),
    /// Handles menu bar output messages.
    Menu(MenuBarOutput),
    /// Handles commands triggered from the main toolbar.
    MainToolbarCommand(ShellCommand),
    /// Handles commands triggered from the format toolbar.
    FormatToolbarCommand(ShellCommand),
    /// Handles output originating from the status bar.
    StatusBar(StatusBarOutput),
    /// Handles output originating from the workspace host.
    Workspace(WorkspaceOutput),
    /// Requests undo from the active workspace view.
    UndoActiveEdit,
    /// Requests redo from the active workspace view.
    RedoActiveEdit,
    /// Marks the active workspace edit history as saved.
    MarkActiveEditSaved { report_id: u64 },
}

/// Reports shell events to the top-level application component.
#[derive(Clone, Debug)]
pub(crate) enum ShellOutput {
    /// Requests a change in main toolbar visibility.
    SetMainToolbarVisible(bool),
    /// Requests a change in format toolbar visibility.
    SetFormatToolbarVisible(bool),
    /// Requests a change in table minimap visibility.
    SetTableMinimapVisible(bool),
    /// Reports a shell command invocation.
    Command(ShellCommand),
    /// Publishes one captured report preview back to the app model.
    PreviewCaptured {
        report_id: u64,
        preview: ReportPreview,
    },
    /// Reports the current table-view report element selection.
    ReportSelectionChanged(Vec<ReportSelection>),
    /// Reports that a table-layout query tab was selected.
    QueryTabSelected { report_id: u64, query_index: usize },
    /// Reports that a page layout changed in the page editor.
    PageLayoutChanged {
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
    /// Reports updated undo/redo availability for one report view.
    PageEditHistoryChanged {
        report_id: u64,
        can_undo: bool,
        can_redo: bool,
        is_dirty: Option<bool>,
    },
}

#[relm4::component(pub(crate))]
impl SimpleComponent for ShellComponent {
    type Init = AppState;
    type Input = ShellInput;
    type Output = ShellOutput;

    view! {
        #[root]
        root = gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            set_spacing: 0,

            #[name(menu_host)]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
            },

            #[name(main_toolbar_host)]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                #[watch]
                set_visible: model.state.ui.show_main_toolbar,
            },

            #[name(format_toolbar_host)]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                #[watch]
                set_visible: model.state.ui.show_format_toolbar,
            },

            gtk::Separator {
                set_orientation: gtk::Orientation::Horizontal,
            },

            #[name(workspace_host)]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_vexpand: true,
                set_hexpand: true,
            },

            gtk::Separator {
                set_orientation: gtk::Orientation::Horizontal,
            },

            #[name(status_host)]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
            }
        }
    }

    /// Launches the child shell components and composes them into the root layout.
    fn init(
        state: Self::Init,
        _root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let menu_bar = MenuBarComponent::builder()
            .launch(MenuBarState::from(&state))
            .forward(sender.input_sender(), ShellInput::Menu);
        let main_toolbar = MainToolbarComponent::builder()
            .launch(state.clone())
            .forward(sender.input_sender(), ShellInput::MainToolbarCommand);
        let format_toolbar = FormatToolbarComponent::builder()
            .launch(state.clone())
            .forward(sender.input_sender(), ShellInput::FormatToolbarCommand);
        let workspace = WorkspaceHostComponent::builder()
            .launch(state.clone())
            .forward(sender.input_sender(), ShellInput::Workspace);
        let status_bar = StatusBarComponent::builder()
            .launch(state.clone())
            .forward(sender.input_sender(), ShellInput::StatusBar);

        let model = ShellComponent {
            state,
            menu_bar,
            main_toolbar,
            format_toolbar,
            workspace,
            status_bar,
        };

        let widgets = view_output!();

        widgets.menu_host.append(model.menu_bar.widget());
        widgets
            .main_toolbar_host
            .append(model.main_toolbar.widget());
        widgets
            .format_toolbar_host
            .append(model.format_toolbar.widget());
        widgets.workspace_host.append(model.workspace.widget());
        widgets.status_host.append(model.status_bar.widget());

        ComponentParts { model, widgets }
    }

    /// Keeps child components synchronized with shell and application state.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            ShellInput::SyncState(state) => {
                self.state = state;
                self.push_child_state();
            }
            ShellInput::Menu(output) => match output {
                MenuBarOutput::SetMainToolbarVisible(is_visible) => {
                    self.state.ui.show_main_toolbar = is_visible;
                    sender
                        .output(ShellOutput::SetMainToolbarVisible(is_visible))
                        .expect("app component should stay alive for shell lifetime");
                    self.push_child_state();
                }
                MenuBarOutput::SetFormatToolbarVisible(is_visible) => {
                    self.state.ui.show_format_toolbar = is_visible;
                    sender
                        .output(ShellOutput::SetFormatToolbarVisible(is_visible))
                        .expect("app component should stay alive for shell lifetime");
                    self.push_child_state();
                }
                MenuBarOutput::SetTableMinimapVisible(is_visible) => {
                    self.state.settings.view.table_layout.show_minimap = is_visible;
                    sender
                        .output(ShellOutput::SetTableMinimapVisible(is_visible))
                        .expect("app component should stay alive for shell lifetime");
                    self.push_child_state();
                }
                MenuBarOutput::Command(command) => {
                    sender
                        .output(ShellOutput::Command(command))
                        .expect("app component should stay alive for shell lifetime");
                }
            },
            ShellInput::MainToolbarCommand(command) | ShellInput::FormatToolbarCommand(command) => {
                sender
                    .output(ShellOutput::Command(command))
                    .expect("app component should stay alive for shell lifetime");
            }
            ShellInput::StatusBar(output) => match output {
                StatusBarOutput::SelectConnection(connection_name) => {
                    sender
                        .output(ShellOutput::Command(ShellCommand::SelectConnection(
                            connection_name,
                        )))
                        .expect("app component should stay alive for shell lifetime");
                }
                StatusBarOutput::SelectSchema(schema_name) => {
                    sender
                        .output(ShellOutput::Command(ShellCommand::SelectSchema(
                            schema_name,
                        )))
                        .expect("app component should stay alive for shell lifetime");
                }
                StatusBarOutput::Command(command) => {
                    sender
                        .output(ShellOutput::Command(command))
                        .expect("app component should stay alive for shell lifetime");
                }
            },
            ShellInput::Workspace(output) => match output {
                WorkspaceOutput::RetryActiveReport => {
                    sender
                        .output(ShellOutput::Command(ShellCommand::RefreshData))
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::CancelActiveReport => {
                    sender
                        .output(ShellOutput::Command(ShellCommand::CancelRefresh))
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::EditQuery => {
                    sender
                        .output(ShellOutput::Command(ShellCommand::EditQueryAtTab(
                            super::ReportDialogInitialTab::Query,
                        )))
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::ManagePrompts => {
                    sender
                        .output(ShellOutput::Command(ShellCommand::EditQueryAtTab(
                            super::ReportDialogInitialTab::Prompts,
                        )))
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::ManageConnections => {
                    sender
                        .output(ShellOutput::Command(ShellCommand::ManageConnections))
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::PreviewCaptured { report_id, preview } => {
                    sender
                        .output(ShellOutput::PreviewCaptured { report_id, preview })
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::ReportSelectionChanged(selection) => {
                    sender
                        .output(ShellOutput::ReportSelectionChanged(selection))
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::QueryTabSelected {
                    report_id,
                    query_index,
                } => {
                    sender
                        .output(ShellOutput::QueryTabSelected {
                            report_id,
                            query_index,
                        })
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::PageLayoutChanged {
                    report_id,
                    page_layout,
                } => {
                    sender
                        .output(ShellOutput::PageLayoutChanged {
                            report_id,
                            page_layout,
                        })
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::PageEditHistoryChanged {
                    report_id,
                    can_undo,
                    can_redo,
                    is_dirty,
                } => {
                    sender
                        .output(ShellOutput::PageEditHistoryChanged {
                            report_id,
                            can_undo,
                            can_redo,
                            is_dirty,
                        })
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::PageAssetsChanged { report_id, assets } => {
                    sender
                        .output(ShellOutput::PageAssetsChanged { report_id, assets })
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::PageAttachmentsChanged {
                    report_id,
                    attachments,
                } => {
                    sender
                        .output(ShellOutput::PageAttachmentsChanged {
                            report_id,
                            attachments,
                        })
                        .expect("app component should stay alive for shell lifetime");
                }
                WorkspaceOutput::Command(command) => {
                    sender
                        .output(ShellOutput::Command(command))
                        .expect("app component should stay alive for shell lifetime");
                }
            },
            ShellInput::UndoActiveEdit => {
                self.workspace
                    .sender()
                    .send(WorkspaceInput::UndoActiveEdit)
                    .expect("workspace component should stay alive for shell lifetime");
            }
            ShellInput::RedoActiveEdit => {
                self.workspace
                    .sender()
                    .send(WorkspaceInput::RedoActiveEdit)
                    .expect("workspace component should stay alive for shell lifetime");
            }
            ShellInput::MarkActiveEditSaved { report_id } => {
                self.workspace
                    .sender()
                    .send(WorkspaceInput::MarkActiveEditSaved { report_id })
                    .expect("workspace component should stay alive for shell lifetime");
            }
        }
    }
}

impl ShellComponent {
    /// Pushes the latest state into child components that render state-dependent UI.
    fn push_child_state(&self) {
        self.menu_bar
            .sender()
            .send(MenuBarInput::SyncState(MenuBarState::from(&self.state)))
            .expect("menu bar component should stay alive for shell lifetime");
        self.status_bar
            .sender()
            .send(StatusBarInput::SyncState(self.state.clone()))
            .expect("status bar component should stay alive for shell lifetime");
        self.main_toolbar
            .sender()
            .send(MainToolbarInput::SyncState(self.state.clone()))
            .expect("main toolbar component should stay alive for shell lifetime");
        self.format_toolbar
            .sender()
            .send(FormatToolbarInput::SyncState(self.state.clone()))
            .expect("format toolbar component should stay alive for shell lifetime");
        self.workspace
            .sender()
            .send(WorkspaceInput::SyncState(self.state.clone()))
            .expect("workspace component should stay alive for shell lifetime");
    }
}
