use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::state::AppState;

use super::{ShellCommand, action_state_for_state, capabilities_for_state};

/// Renders the compact main toolbar and forwards button clicks as shell commands.
pub(crate) struct MainToolbarComponent {
    state: AppState,
    current_zoom_percent: Rc<Cell<f64>>,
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

            append = &create_toolbar_button(
                "document-new-symbolic",
                "New",
                sender.input_sender().clone(),
                ShellCommand::New,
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
                set_sensitive: action_state_for_state(&model.state).can_format,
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
                set_sensitive: action_state_for_state(&model.state).can_format,
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::Redo));
                },
            },
            append = &create_toolbar_separator(),
            append = &create_toolbar_button(
                "accessories-text-editor-symbolic",
                "Edit Report",
                sender.input_sender().clone(),
                ShellCommand::EditQuery,
            ),
            #[name(show_prompt_button)]
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Show Prompt"),
                set_child: Some(&gtk::Image::from_icon_name("dialog-question-symbolic")),
                #[watch]
                set_sensitive: model.state.active_report_uses_defined_prompt_tokens(),
                connect_clicked[sender] => move |_| {
                    sender.input(MainToolbarInput::Trigger(ShellCommand::ShowPrompt));
                },
            },
            append = &create_toolbar_button(
                "view-refresh-symbolic",
                "Refresh Data",
                sender.input_sender().clone(),
                ShellCommand::RefreshData,
            ),
            append = &create_toolbar_separator(),
            #[name(zoom_button)]
            gtk::MenuButton {
                set_has_frame: true,
                set_tooltip_text: Some("Zoom"),
                set_child: Some(&gtk::Image::from_icon_name("edit-find-symbolic")),
                #[watch]
                set_sensitive: model.state.has_active_report()
                    && capabilities_for_state(&model.state).supports_zoom,
            },
        }
    }

    /// Builds the static toolbar view.
    fn init(
        state: Self::Init,
        _root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let current_zoom_percent = Rc::new(Cell::new(state.active_zoom_percent()));
        let model = MainToolbarComponent {
            state,
            current_zoom_percent: current_zoom_percent.clone(),
        };
        let widgets = view_output!();
        widgets.zoom_button.set_popover(Some(&build_zoom_popover(
            sender.input_sender().clone(),
            current_zoom_percent,
        )));
        ComponentParts { model, widgets }
    }

    /// Emits the clicked command as the toolbar output.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            MainToolbarInput::SyncState(state) => {
                self.current_zoom_percent.set(state.active_zoom_percent());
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

/// Builds the main-toolbar popover used to apply runtime zoom changes quickly.
fn build_zoom_popover(
    input_sender: relm4::Sender<MainToolbarInput>,
    current_zoom_percent: Rc<Cell<f64>>,
) -> gtk::Popover {
    const ZOOM_POPOVER_CONTENT_WIDTH: i32 = 252;

    let popover = gtk::Popover::new();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_margin_top(10);
    root.set_margin_bottom(10);
    root.set_margin_start(10);
    root.set_margin_end(10);

    let slider = gtk::Scale::with_range(gtk::Orientation::Horizontal, 5.0, 500.0, 1.0);
    slider.set_hexpand(false);
    slider.set_width_request(ZOOM_POPOVER_CONTENT_WIDTH);
    slider.set_draw_value(false);
    slider.set_value(current_zoom_percent.get().round());
    root.append(&slider);

    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    controls.set_width_request(ZOOM_POPOVER_CONTENT_WIDTH);
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_width_chars(10);
    entry.set_text(&format_zoom_percent(current_zoom_percent.get()));
    controls.append(&entry);

    let reset_button = gtk::Button::from_icon_name("zoom-original-symbolic");
    reset_button.set_tooltip_text(Some("Reset Zoom"));
    controls.append(&reset_button);
    root.append(&controls);

    let syncing = Rc::new(Cell::new(false));
    {
        let slider = slider.clone();
        let entry = entry.clone();
        let current_zoom_percent = current_zoom_percent.clone();
        let syncing = syncing.clone();
        popover.connect_show(move |_| {
            syncing.set(true);
            let zoom_percent = current_zoom_percent.get();
            slider.set_value(zoom_percent.round());
            entry.set_text(&format_zoom_percent(zoom_percent));
            syncing.set(false);
        });
    }

    {
        let input_sender = input_sender.clone();
        let entry = entry.clone();
        let syncing = syncing.clone();
        slider.connect_value_changed(move |slider| {
            if syncing.get() {
                return;
            }

            let rounded_value = slider.value().round().clamp(5.0, 500.0);
            if (slider.value() - rounded_value).abs() > f64::EPSILON {
                syncing.set(true);
                slider.set_value(rounded_value);
                syncing.set(false);
            }
            entry.set_text(&format_zoom_percent(rounded_value));
            input_sender.emit(MainToolbarInput::Trigger(ShellCommand::ApplyZoomPercent(
                format_zoom_percent(rounded_value),
            )));
        });
    }

    {
        let input_sender = input_sender.clone();
        entry.connect_activate(move |entry| {
            input_sender.emit(MainToolbarInput::Trigger(ShellCommand::ApplyZoomPercent(
                entry.text().to_string(),
            )));
        });
    }

    {
        let input_sender = input_sender.clone();
        let slider = slider.clone();
        let entry = entry.clone();
        let syncing = syncing.clone();
        reset_button.connect_clicked(move |_| {
            syncing.set(true);
            slider.set_value(100.0);
            entry.set_text("100%");
            syncing.set(false);
            input_sender.emit(MainToolbarInput::Trigger(ShellCommand::ApplyZoomPercent(
                String::from("100%"),
            )));
        });
    }

    popover.set_child(Some(&root));
    popover
}

/// Formats one zoom percentage for the compact toolbar controls.
fn format_zoom_percent(zoom_percent: f64) -> String {
    if (zoom_percent.fract()).abs() < f64::EPSILON {
        format!("{zoom_percent:.0}%")
    } else {
        format!("{zoom_percent:.2}%")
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
