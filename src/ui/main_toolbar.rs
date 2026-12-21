use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::state::AppState;

use super::{ShellCommand, action_state_for_state, capabilities_for_state};

/// Renders the compact main toolbar and forwards button clicks as shell commands.
pub(crate) struct MainToolbarComponent {
    state: AppState,
}

/// Defines the internal button-click messages for the main toolbar.
#[derive(Debug)]
pub enum MainToolbarInput {
    /// Replaces the toolbar snapshot with the latest application state.
    SyncState(AppState),
    /// Reports the shell command associated with the clicked button.
    Trigger(ShellCommand),
}

#[relm4::component(pub(crate))]
impl SimpleComponent for MainToolbarComponent {
    type Init = AppState;
    type Input = MainToolbarInput;
    type Output = ShellCommand;

    view! {
        #[root]
        root = gtk::Box {
            set_orientation: gtk::Orientation::Horizontal,
            set_spacing: 4,
            set_margin_top: 4,
            set_margin_bottom: 4,
            set_margin_start: 6,
            set_margin_end: 6,
            // Lets themes restyle the toolbar buttons (for example as flat buttons).
            add_css_class: "akh-main-toolbar",

            append = &create_toolbar_button(
                "document-new-symbolic",
                "New",
                sender.input_sender().clone(),
                ShellCommand::New,
            ),
            // In the usual order: New, Open, Save, Close.
            append = &create_toolbar_button(
                "document-open-symbolic",
                "Open",
                sender.input_sender().clone(),
                ShellCommand::Open,
            ),
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Save"),
                set_child: Some(&gtk::Image::from_icon_name("media-floppy-symbolic")),
                #[watch]
                set_sensitive: model.state.has_active_report(),
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Save));
                },
            },
            // Like Save, only while a report is open, as Close is in the File menu.
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Close"),
                set_child: Some(&gtk::Image::from_icon_name("window-close-symbolic")),
                #[watch]
                set_sensitive: model.state.has_active_report(),
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Close));
                },
            },
            append = &create_toolbar_separator(),
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Print"),
                set_child: Some(&gtk::Image::from_icon_name("document-print-symbolic")),
                #[watch]
                set_visible: capabilities_for_state(&model.state).supports_print,
                #[watch]
                set_sensitive: action_state_for_state(&model.state).can_print,
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Print));
                },
            },
            append = &create_toolbar_separator(),
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Cut"),
                set_child: Some(&gtk::Image::from_icon_name("edit-cut-symbolic")),
                #[watch]
                set_visible: capabilities_for_state(&model.state).supports_cut,
                #[watch]
                set_sensitive: action_state_for_state(&model.state).can_cut,
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Cut));
                },
            },
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Copy"),
                set_child: Some(&gtk::Image::from_icon_name("edit-copy-symbolic")),
                #[watch]
                set_visible: capabilities_for_state(&model.state).supports_copy,
                #[watch]
                set_sensitive: action_state_for_state(&model.state).can_copy,
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Copy));
                },
            },
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Paste"),
                set_child: Some(&gtk::Image::from_icon_name("edit-paste-symbolic")),
                #[watch]
                set_visible: capabilities_for_state(&model.state).supports_paste,
                #[watch]
                set_sensitive: action_state_for_state(&model.state).can_paste,
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Paste));
                },
            },
            append = &create_toolbar_separator(),
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Undo"),
                set_child: Some(&gtk::Image::from_icon_name("edit-undo-symbolic")),
                #[watch]
                set_visible: capabilities_for_state(&model.state).supports_formatting,
                #[watch]
                set_sensitive: action_state_for_state(&model.state).can_undo,
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Undo));
                },
            },
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Redo"),
                set_child: Some(&gtk::Image::from_icon_name("edit-redo-symbolic")),
                #[watch]
                set_visible: capabilities_for_state(&model.state).supports_formatting,
                #[watch]
                set_sensitive: action_state_for_state(&model.state).can_redo,
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Redo));
                },
            },
            append = &create_toolbar_separator(),
            // Only while a report is open, as Edit Report is in the Report menu.
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Edit Report"),
                set_child: Some(&gtk::Image::from_icon_name("accessories-text-editor-symbolic")),
                #[watch]
                set_sensitive: model.state.has_active_report(),
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::EditQuery));
                },
            },
            #[name(show_prompt_button)]
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Show Prompt"),
                set_child: Some(&gtk::Image::from_icon_name(crate::icons::PROMPT_ICON_NAME)),
                #[watch]
                set_sensitive: model.state.active_report_uses_defined_prompt_tokens(),
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::ShowPrompt));
                },
            },
            // Only while a report is open, as Refresh Data is in the Report menu.
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Refresh Data"),
                set_child: Some(&gtk::Image::from_icon_name("view-refresh-symbolic")),
                #[watch]
                set_sensitive: model.state.has_active_report(),
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::RefreshData));
                },
            },
        }
    }

    /// Builds the static toolbar view.
    fn init(
        state: Self::Init,
        _root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let model = MainToolbarComponent { state };
        let widgets = view_output!();
        crate::ui::toolbar_dividers::keep_dividers_single(&_root);
        ComponentParts { model, widgets }
    }

    /// Emits the clicked command as the toolbar output.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            MainToolbarInput::SyncState(state) => {
                self.state = state;
            }
            MainToolbarInput::Trigger(command) => {
                sender
                    .output(command)
                    .expect("shell component should stay alive for toolbar lifetime");
            }
        }
    }
}

/// Creates one icon-only toolbar button that feeds the Relm4 message loop.
fn create_toolbar_button(
    icon_name: &str,
    tooltip: &str,
    input_sender: relm4::Sender<MainToolbarInput>,
    command: ShellCommand,
) -> gtk::Button {
    let button = gtk::Button::builder().has_frame(true).build();
    button.set_child(Some(&gtk::Image::from_icon_name(icon_name)));
    button.set_tooltip_text(Some(tooltip));
    button.connect_clicked(move |_| {
        input_sender.emit(MainToolbarInput::Trigger(command.clone()));
    });
    button
}

/// Creates a vertical visual separator between toolbar groups.
fn create_toolbar_separator() -> gtk::Separator {
    gtk::Separator::new(gtk::Orientation::Vertical)
}
