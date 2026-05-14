use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::state::AppState;

use super::ShellCommand;

/// Renders the format toolbar and derives control state from the shared app snapshot.
pub(crate) struct FormatToolbarComponent {
    state: AppState,
}

/// Defines the internal messages for the format toolbar.
#[derive(Debug)]
pub enum FormatToolbarInput {
    /// Replaces the toolbar snapshot with the latest application state.
    SyncState(AppState),
    /// Reports the shell command associated with a clicked formatting control.
    Trigger(ShellCommand),
}

#[relm4::component(pub(crate))]
impl SimpleComponent for FormatToolbarComponent {
    type Init = AppState;
    type Input = FormatToolbarInput;
    type Output = ShellCommand;

    view! {
        #[root]
        root = gtk::Box {
            set_orientation: gtk::Orientation::Horizontal,
            set_spacing: 4,
            set_margin_bottom: 4,
            set_margin_start: 6,
            set_margin_end: 6,

            #[name(font_selector)]
            gtk::ComboBoxText {},
            #[name(font_size_selector)]
            gtk::ComboBoxText {},
            #[name(color_button)]
            gtk::ColorButton {
                set_tooltip_text: Some("Font Color"),
                #[watch]
                set_sensitive: model.state.has_report_selection(),
            },
            append = &create_toolbar_separator(),
            #[name(bold_button)]
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Bold Text"),
                set_child: Some(&gtk::Image::from_icon_name("format-text-bold-symbolic")),
                #[watch]
                set_sensitive: model.state.has_report_selection(),
                connect_clicked[sender] => move |_| {
                    sender.input(FormatToolbarInput::Trigger(ShellCommand::BoldText));
                },
            },
            #[name(italic_button)]
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Italic Text"),
                set_child: Some(&gtk::Image::from_icon_name("format-text-italic-symbolic")),
                #[watch]
                set_sensitive: model.state.has_report_selection(),
                connect_clicked[sender] => move |_| {
                    sender.input(FormatToolbarInput::Trigger(ShellCommand::ItalicText));
                },
            },
            #[name(underline_button)]
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Underline Text"),
                set_child: Some(&gtk::Image::from_icon_name("format-text-underline-symbolic")),
                #[watch]
                set_sensitive: model.state.has_report_selection(),
                connect_clicked[sender] => move |_| {
                    sender.input(FormatToolbarInput::Trigger(ShellCommand::UnderlineText));
                },
            },
            append = &create_toolbar_separator(),
            #[name(align_left_button)]
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Align Left"),
                set_child: Some(&gtk::Image::from_icon_name("format-justify-left-symbolic")),
                #[watch]
                set_sensitive: model.state.has_report_selection(),
                connect_clicked[sender] => move |_| {
                    sender.input(FormatToolbarInput::Trigger(ShellCommand::AlignLeft));
                },
            },
            #[name(align_center_button)]
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Align Center"),
                set_child: Some(&gtk::Image::from_icon_name("format-justify-center-symbolic")),
                #[watch]
                set_sensitive: model.state.has_report_selection(),
                connect_clicked[sender] => move |_| {
                    sender.input(FormatToolbarInput::Trigger(ShellCommand::AlignCenter));
                },
            },
            #[name(align_right_button)]
            gtk::Button {
                set_has_frame: true,
                set_tooltip_text: Some("Align Right"),
                set_child: Some(&gtk::Image::from_icon_name("format-justify-right-symbolic")),
                #[watch]
                set_sensitive: model.state.has_report_selection(),
                connect_clicked[sender] => move |_| {
                    sender.input(FormatToolbarInput::Trigger(ShellCommand::AlignRight));
                },
            },
            append = &create_toolbar_separator(),
                gtk::Box {
                    set_orientation: gtk::Orientation::Horizontal,
                    set_spacing: 0,
                    #[watch]
                    set_sensitive: model.state.has_active_report(),

                    gtk::Button {
                        set_has_frame: true,
                    set_tooltip_text: Some("Zoom Out"),
                    set_child: Some(&gtk::Image::from_icon_name("zoom-out-symbolic")),
                    connect_clicked[sender] => move |_| {
                        sender.input(FormatToolbarInput::Trigger(ShellCommand::ZoomOut));
                    },
                },

                #[name(zoom_entry)]
                gtk::Entry {
                    set_width_chars: 7,
                    set_max_width_chars: 7,
                    set_size_request: (72, -1),
                    #[watch]
                    set_text: &model.state.active_zoom_percent_text(),
                    set_tooltip_text: Some("Current Zoom"),
                    connect_activate[sender] => move |entry| {
                        sender.input(FormatToolbarInput::Trigger(
                            ShellCommand::ApplyZoomPercent(entry.text().to_string())
                        ));
                    },
                },

                gtk::Button {
                    set_has_frame: true,
                    set_tooltip_text: Some("Zoom In"),
                    set_child: Some(&gtk::Image::from_icon_name("zoom-in-symbolic")),
                    connect_clicked[sender] => move |_| {
                        sender.input(FormatToolbarInput::Trigger(ShellCommand::ZoomIn));
                    },
                }
            },
        }
    }

    /// Builds the initial toolbar view.
    fn init(
        state: Self::Init,
        _root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let model = FormatToolbarComponent { state };
        let widgets = view_output!();
        populate_font_selector(&widgets.font_selector);
        populate_font_size_selector(&widgets.font_size_selector);
        ComponentParts { model, widgets }
    }

    /// Emits the clicked command as the toolbar output and keeps the toolbar
    /// synchronized with state updates from the shell.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            FormatToolbarInput::SyncState(state) => self.state = state,
            FormatToolbarInput::Trigger(command) => {
                sender
                    .output(command)
                    .expect("shell component should stay alive for toolbar lifetime");
            }
        }
    }
}

/// Populates the placeholder font selector shown in the toolbar.
fn populate_font_selector(selector: &gtk::ComboBoxText) {
    /*
     * The shell only needs a lightweight placeholder today. Real system font
     * discovery can be introduced later without changing the toolbar layout.
     */
    for font_name in ["Sans", "Serif", "Monospace"] {
        selector.append_text(font_name);
    }
    selector.set_active(Some(0));
    selector.set_tooltip_text(Some("Font"));
}

/// Populates the placeholder font-size selector shown in the toolbar.
fn populate_font_size_selector(selector: &gtk::ComboBoxText) {
    for size in [
        "8", "9", "10", "11", "12", "14", "16", "18", "20", "24", "28", "36",
    ] {
        selector.append_text(size);
    }
    selector.set_active(Some(4));
    selector.set_tooltip_text(Some("Font Size"));
}

/// Creates a vertical visual separator between toolbar groups.
fn create_toolbar_separator() -> gtk::Separator {
    gtk::Separator::new(gtk::Orientation::Vertical)
}
