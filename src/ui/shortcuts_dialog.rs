//! The keyboard shortcuts window. One window covers the whole app, grouped by what the shortcuts are for. It is an
//! ordinary window, so it can be resized, and it opens at a share of the main window's height.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::gtk::glib;
use std::rc::Rc;

/// The width of the shortcuts window.
const WINDOW_WIDTH: i32 = 600;
/// The share of the main window's height that the shortcuts window opens at.
const WINDOW_SHARE: f64 = 0.7;
/// The least height the window opens at, so that a main window made very small still shows some shortcuts.
const MIN_HEIGHT: i32 = 360;
/// The height used before the main window has been given a size.
const UNSIZED_HEIGHT: i32 = 700;

/// Shows the keyboard shortcuts of the whole app, as a window over `parent`.
pub(crate) fn present(parent: &gtk::ApplicationWindow) {
    install_css();
    let window = adw::Window::builder()
        .title("Keyboard Shortcuts")
        .transient_for(parent)
        .modal(true)
        .default_width(WINDOW_WIDTH)
        .default_height(height_for(parent.height()))
        .build();

    let search = gtk::SearchEntry::builder().placeholder_text("Search shortcuts").width_request(280).build();
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&search));

    // The sections are listed in one scrolling column. The tabs above it scroll the column to a section.
    let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
    content.set_margin_top(12);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&content).build();
    // The tabs wrap onto a second line when the window is narrow, as the section names do in GNOME's own windows.
    let tabs = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(false).column_spacing(6).row_spacing(6).halign(gtk::Align::Center).max_children_per_line(8).build();
    tabs.set_margin_top(12);
    tabs.set_margin_bottom(6);

    let mut listed: Vec<(gtk::Widget, Vec<(gtk::ListBoxRow, String)>)> = Vec::new();
    let mut first_tab: Option<gtk::ToggleButton> = None;
    for (title, items) in SECTIONS {
        let heading = gtk::Label::builder().label(*title).xalign(0.0).css_classes(["heading"]).build();
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        let mut rows = Vec::new();
        for (name, accelerator) in items.iter() {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.set_margin_top(10);
            line.set_margin_bottom(10);
            line.set_margin_start(12);
            line.set_margin_end(12);
            line.append(&gtk::Label::builder().label(*name).xalign(0.0).hexpand(true).build());
            line.append(&keycaps(accelerator));
            let row = gtk::ListBoxRow::builder().activatable(false).child(&line).build();
            list.append(&row);
            rows.push((row, name.to_lowercase()));
        }
        let anchor = gtk::Box::new(gtk::Orientation::Vertical, 6);
        anchor.append(&heading);
        anchor.append(&list);
        content.append(&anchor);

        let tab = gtk::ToggleButton::builder().label(*title).css_classes(["pill", "shortcut-tab"]).build();
        match &first_tab {
            Some(first) => tab.set_group(Some(first)),
            None => {
                tab.set_active(true);
                first_tab = Some(tab.clone());
            }
        }
        tab.connect_toggled({
            let (anchor, content, vadjustment) = (anchor.clone(), content.clone(), scroll.vadjustment());
            move |tab| {
                if tab.is_active()
                    && let Some(bounds) = anchor.compute_bounds(&content)
                {
                    vadjustment.set_value(f64::from(bounds.y()));
                }
            }
        });
        tabs.append(&tab);
        listed.push((anchor.upcast(), rows));
    }

    // Searching hides the rows that do not match, and the sections left with none.
    let listed = Rc::new(listed);
    search.connect_search_changed({
        let listed = listed.clone();
        move |search| {
            let query = search.text().to_lowercase();
            for (anchor, rows) in listed.iter() {
                let mut any = false;
                for (row, name) in rows {
                    let shown = query.is_empty() || name.contains(&query);
                    row.set_visible(shown);
                    any |= shown;
                }
                anchor.set_visible(any);
            }
        }
    });

    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.append(&tabs);
    body.append(&scroll);
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&body));
    window.set_content(Some(&toolbar));

    // Escape closes the window, unless the search box is being typed in, where it clears the search.
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed({
        let (window, search) = (window.clone(), search.clone());
        move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape && !search.has_focus() {
                window.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);

    window.present();
}

/// The height the window opens at for a main window of `window_height`: a share of it, with a floor for a window that
/// is small. Before the main window has a size, the height is a fixed one.
fn height_for(window_height: i32) -> i32 {
    if window_height <= 0 {
        return UNSIZED_HEIGHT;
    }
    (f64::from(window_height) * WINDOW_SHARE).round().max(f64::from(MIN_HEIGHT)) as i32
}

/// The style of the keys: a small raised box, as in the rest of the GNOME shortcut windows.
const CSS: &str = "
button.pill.shortcut-tab { min-height: 0; padding: 2px 10px; font-size: 90%; }
.shortcut-keycap { padding: 2px 8px; border-radius: 6px; font-size: 90%; background-color: alpha(currentColor, 0.08); border: 1px solid alpha(currentColor, 0.15); }
";

/// Adds the keycap style to the display, once.
fn install_css() {
    thread_local! {
        static INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if INSTALLED.with(|installed| installed.replace(true)) {
        return;
    }
    let Some(display) = gtk::gdk::Display::default() else { return };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
}

/// The keys of an accelerator, each as a keycap: `Ctrl`, `Shift` and then the key.
fn keycaps(accelerator: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    row.set_valign(gtk::Align::Center);
    let (key, modifiers) = gtk::accelerator_parse(accelerator).unwrap_or((gtk::gdk::Key::VoidSymbol, gtk::gdk::ModifierType::empty()));
    let label = gtk::accelerator_get_label(key, modifiers);
    for part in label.split('+') {
        row.append(&gtk::Label::builder().label(part).css_classes(["shortcut-keycap"]).build());
    }
    row
}

/// The shortcuts, by section. Each is a name and an accelerator in GTK's form.
const SECTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "Reports",
        &[
            ("New Report", "<Primary>n"),
            ("Open Report", "<Primary>o"),
            ("Close Report", "<Primary>w"),
            ("Save", "<Primary>s"),
            ("Save As", "<Primary><Shift>s"),
            ("Next Report", "<Primary>Tab"),
            ("Refresh Data", "F5"),
            ("Edit Query", "<Primary><Shift>e"),
            ("Show Prompt", "<Primary><Shift>p"),
        ],
    ),
    (
        "Editing",
        &[
            ("Undo", "<Primary>z"),
            ("Redo", "<Primary><Shift>z"),
            ("Cut", "<Primary>x"),
            ("Copy", "<Primary>c"),
            ("Copy with Formatting", "<Primary><Shift>c"),
            ("Paste", "<Primary>v"),
            ("Find", "<Primary>f"),
        ],
    ),
    (
        "Views and Output",
        &[
            ("Table Layout", "<Alt>1"),
            ("Page Layout", "<Alt>2"),
            ("Export", "<Primary>e"),
            ("Print", "<Primary>p"),
            ("Preferences", "<Primary>comma"),
        ],
    ),
    (
        "Assistant",
        &[
            ("Send Message", "Return"),
            ("New Line", "<Shift>Return"),
            ("Stop the Response", "Escape"),
            ("Stop the Response from Any Window", "F12"),
            ("Accept a Suggestion", "Tab"),
            ("Paste a Picture or File", "<Primary>v"),
        ],
    ),
    ("App", &[("About Akhsia", "F1")]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_opens_at_a_share_of_the_main_window_with_a_floor() {
        assert_eq!(height_for(1000), 700);
        assert_eq!(height_for(800), 560);
        assert_eq!(height_for(300), MIN_HEIGHT, "a small window still gets the least height");
        assert_eq!(height_for(0), UNSIZED_HEIGHT);
    }

    #[gtk::test]
    fn every_shortcut_is_an_accelerator_gtk_can_read() {
        for (section, items) in SECTIONS {
            assert!(!items.is_empty(), "{section} lists a shortcut");
            for (name, accelerator) in items.iter() {
                assert!(gtk::ShortcutTrigger::parse_string(accelerator).is_some(), "{name} has the accelerator {accelerator}");
            }
        }
    }

    #[gtk::test]
    fn the_window_opens_over_its_main_window_and_can_be_screenshotted() {
        adw::init().unwrap();
        let main = gtk::ApplicationWindow::builder().application(&relm4::main_application()).default_width(900).default_height(1000).build();
        main.set_child(Some(&gtk::Label::new(Some("Akhsia"))));
        main.present();
        for _ in 0..50 {
            glib::MainContext::default().iteration(false);
        }
        present(&main);
        for _ in 0..200 {
            glib::MainContext::default().iteration(false);
        }
        let window = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|top| top.downcast::<gtk::Window>().ok())
            .find(|top| top.title().as_deref() == Some("Keyboard Shortcuts"))
            .expect("the shortcuts window is open");
        assert!(window.is_visible());
        assert!(window.is_resizable(), "the window can be resized");
        let paintable = gtk::WidgetPaintable::new(Some(&window));
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, window.width() as f64, window.height() as f64);
        if let Some(node) = snapshot.to_node() {
            let renderer = window.native().and_then(|native| native.renderer()).expect("the window is realised");
            let path = std::env::temp_dir().join("akhsia-shortcuts.png");
            renderer.render_texture(node, None).save_to_png(&path).unwrap();
            eprintln!("SHORTCUTS SCREENSHOT {}", path.display());
        }
        window.destroy();
        main.destroy();
    }
}
