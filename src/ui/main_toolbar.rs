use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::ShellCommand;

/// Renders the compact main toolbar and forwards button clicks as shell commands.
pub(crate) struct MainToolbarComponent;

/// Defines the internal button-click messages for the main toolbar.
#[derive(Debug)]
pub enum MainToolbarInput {
    /// Reports the shell command associated with the clicked button.
    Trigger(ShellCommand),
}

#[relm4::component(pub(crate))]
impl SimpleComponent for MainToolbarComponent {
    type Init = ();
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

            append = &create_toolbar_button(
                "document-new-symbolic",
                "New",
                sender.input_sender().clone(),
                ShellCommand::New,
            ),
            append = &create_toolbar_button(
                "document-open-symbolic",
                "Open",
                sender.input_sender().clone(),
                ShellCommand::Open,
            ),
            append = &create_toolbar_button(
                "window-close-symbolic",
                "Close",
                sender.input_sender().clone(),
                ShellCommand::Close,
            ),
            append = &create_toolbar_separator(),
            append = &create_toolbar_button(
                "document-print-symbolic",
                "Print",
                sender.input_sender().clone(),
                ShellCommand::Print,
            ),
            append = &create_toolbar_separator(),
            append = &create_toolbar_button(
                "edit-cut-symbolic",
                "Cut",
                sender.input_sender().clone(),
                ShellCommand::Cut,
            ),
            append = &create_toolbar_button(
                "edit-copy-symbolic",
                "Copy",
                sender.input_sender().clone(),
                ShellCommand::Copy,
            ),
            append = &create_toolbar_button(
                "edit-paste-symbolic",
                "Paste",
                sender.input_sender().clone(),
                ShellCommand::Paste,
            ),
            append = &create_toolbar_separator(),
            append = &create_toolbar_button(
                "edit-undo-symbolic",
                "Undo",
                sender.input_sender().clone(),
                ShellCommand::Undo,
            ),
            append = &create_toolbar_button(
                "edit-redo-symbolic",
                "Redo",
                sender.input_sender().clone(),
                ShellCommand::Redo,
            ),
            append = &create_toolbar_separator(),
            append = &create_toolbar_button(
                "accessories-text-editor-symbolic",
                "Edit Query",
                sender.input_sender().clone(),
                ShellCommand::EditQuery,
            ),
            append = &create_toolbar_button(
                "view-refresh-symbolic",
                "Refresh Data",
                sender.input_sender().clone(),
                ShellCommand::RefreshData,
            ),
        }
    }

    /// Builds the static toolbar view.
    fn init(
        _init: Self::Init,
        _root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let model = MainToolbarComponent;
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    /// Emits the clicked command as the toolbar output.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        let MainToolbarInput::Trigger(command) = message;
        sender
            .output(command)
            .expect("shell component should stay alive for toolbar lifetime");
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
