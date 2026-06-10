use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::appimage_desktop_integration::integration_status_text;
use crate::app_settings::AppSettings;

/// Opens the first-run desktop integration prompt for AppImage builds.
pub(crate) fn show_desktop_integration_prompt<F, G>(
    parent: &gtk::ApplicationWindow,
    settings: &AppSettings,
    on_install: F,
    on_not_now: G,
)
where
    F: Fn() + 'static,
    G: Fn() + 'static,
{
    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title("Desktop Integration")
        .default_width(520)
        .default_height(220)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);

    let title = gtk::Label::new(Some("Install desktop integration for Akhsia?"));
    title.set_xalign(0.0);
    title.add_css_class("title-3");
    root.append(&title);

    let body = gtk::Label::new(Some(&integration_status_text(settings)));
    body.set_wrap(true);
    body.set_xalign(0.0);
    root.append(&body);

    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    root.append(&spacer);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let not_now_button = gtk::Button::with_label("Not now");
    let install_button = gtk::Button::with_label("Install integration");
    footer.append(&not_now_button);
    footer.append(&install_button);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    root.append(&footer);
    dialog.set_child(Some(&root));

    {
        let dialog = dialog.clone();
        not_now_button.connect_clicked(move |_| {
            on_not_now();
            dialog.close();
        });
    }

    {
        let dialog = dialog.clone();
        install_button.connect_clicked(move |_| {
            on_install();
            dialog.close();
        });
    }

    dialog.present();
}
