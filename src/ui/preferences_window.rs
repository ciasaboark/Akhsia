use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use crate::app_update::{self, CheckOutcome};

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::gdk;

use crate::app_settings::{
    AppSettings, MINIMAP_DIFF_SENSITIVITY_MAX, MINIMAP_DIFF_SENSITIVITY_MIN, PreferenceValue,
    TableMinimapMode, TableTextStylePreference,
};
use crate::appimage_desktop_integration::{
    has_desktop_integration, integration_status_text, is_appimage_build,
};

use super::font_style_widget::{
    TextStyleWidgetCapabilities, apply_text_style_patch_with_capabilities, text_style_rows,
};
use super::workspace::page_layout::editor::panel_rows::card_row;
use super::format_preferences::build_formats_page;

/// Receives a changed preference: its key and the new value.
type OnChange = Rc<dyn Fn(String, PreferenceValue)>;

/// The width below which the sidebar and the page no longer fit side by side, and the window shows one at a time.
const COLLAPSE_BELOW_SP: u32 = 600;

/// One entry of the sidebar: a page of settings, and whether a separator is drawn above its entry.
struct Section {
    page: adw::PreferencesPage,
    separator_above: bool,
}

impl Section {
    fn title(&self) -> String {
        self.page.title().to_string()
    }
}

thread_local! {
    /// A section asked for by name, to show when the window is next presented.
    static REQUESTED_SECTION: RefCell<Option<String>> = const { RefCell::new(None) };
    /// A row to point out in that section.
    static REQUESTED_ROW: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Shows a section by its title in the window that is open.
    static SELECTOR: RefCell<Option<Rc<dyn Fn(&str)>>> = const { RefCell::new(None) };
}

/// Has the window point out the row or group titled `title` in the section it is asked to show.
pub(crate) fn request_highlight(title: &str) {
    REQUESTED_ROW.with(|requested| *requested.borrow_mut() = Some(title.to_owned()));
}

/// Has the window show the section titled `title` the next time it is presented.
pub(crate) fn request_section(title: &str) {
    REQUESTED_SECTION.with(|requested| *requested.borrow_mut() = Some(title.to_owned()));
}

fn show_requested_section() {
    let requested = REQUESTED_SECTION.with(|requested| requested.borrow_mut().take());
    let selector = SELECTOR.with(|selector| selector.borrow().clone());
    if let (Some(title), Some(select)) = (requested, selector) {
        select(&title);
    }
    let row = REQUESTED_ROW.with(|requested| requested.borrow_mut().take());
    let window = relm4::main_application().windows().into_iter().find(|window| window.widget_name() == "akhsia-preferences");
    if let (Some(title), Some(window)) = (row, window) {
        // After the window has been laid out, so that it can be scrolled.
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || highlight(window.upcast_ref(), &title));
    }
}

/// Scrolls to the row or group titled `title` that can be seen, and marks it for a moment.
fn highlight(root: &gtk::Widget, title: &str) {
    let Some(found) = find_titled(root, title) else { return };
    let target = if found.is_focusable() { Some(found.clone()) } else { first_focusable(&found) };
    // Focusing scrolls the page to it.
    if let Some(target) = target {
        target.grab_focus();
    }
    crate::ui::assistant::style::install();
    found.add_css_class("assistant-highlight");
    gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(4), move || found.remove_css_class("assistant-highlight"));
}

fn find_titled(widget: &gtk::Widget, title: &str) -> Option<gtk::Widget> {
    if !widget.is_child_visible() || !widget.is_visible() {
        return None;
    }
    let matches = widget.downcast_ref::<adw::PreferencesRow>().is_some_and(|row| row.title() == title)
        || widget.downcast_ref::<adw::PreferencesGroup>().is_some_and(|group| group.title() == title);
    if matches {
        return Some(widget.clone());
    }
    children(widget).find_map(|child| find_titled(&child, title))
}

fn first_focusable(widget: &gtk::Widget) -> Option<gtk::Widget> {
    children(widget).find_map(|child| if child.is_focusable() && child.is_visible() { Some(child) } else { first_focusable(&child) })
}

fn children(widget: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> {
    std::iter::successors(widget.first_child(), |child| child.next_sibling())
}

thread_local! {
    /// The section that was showing when the window was last closed, so that it opens there again.
    static LAST_SECTION: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

/// Builds the pages of settings, in the order of the sidebar. Related pages are grouped, and a separator is drawn
/// between the groups.
fn build_sections(
    settings: &AppSettings,
    on_change: &OnChange,
    on_install_desktop_integration: Rc<dyn Fn()>,
    on_set_default_desktop_application: Rc<dyn Fn()>,
    appimage: bool,
) -> Vec<Section> {
    let mut sections = vec![
        // How reports look and are made.
        Section { page: build_reports_page(settings, on_change), separator_above: false },
        Section { page: build_table_layout_page(settings, on_change), separator_above: false },
        Section { page: build_formats_page(&settings.formats, on_change.clone()), separator_above: false },
    ];
    // The Windows-style themes only make sense on Windows.
    if cfg!(windows) {
        sections.push(Section { page: build_appearance_page(settings, on_change), separator_above: false });
    }
    sections.extend([
        // Reports that run by themselves.
        Section { page: build_scheduler_page(settings, on_change), separator_above: true },
        Section { page: build_notifications_page(settings, on_change), separator_above: false },
        // Finding and installing newer versions.
        Section { page: build_updates_page(settings, on_change), separator_above: true },
        // What leaves the computer.
        Section { page: build_analytics_page(settings, on_change), separator_above: true },
    ]);
    if let Some(assistant) = crate::assistant::service::current() {
        sections.push(Section { page: super::assistant::settings_page::build(&assistant), separator_above: true });
    }
    // A portable Windows copy registers itself with Explorer only when asked; the installer does it automatically.
    #[cfg(windows)]
    if cfg!(feature = "portable_config") {
        sections.push(Section { page: build_windows_integration_page(), separator_above: true });
    }
    if appimage {
        sections.push(Section {
            page: build_desktop_integration_page(settings, on_install_desktop_integration, on_set_default_desktop_application),
            separator_above: true,
        });
    }
    sections
}

/// Presents the singleton independent, resizable, non-modal Preferences window.
///
/// The window is laid out like GNOME Settings: a list of sections on the left and the settings of the selected
/// section on the right. Reports, Table Layout and Formats, then Scheduler and Notifications, then Analytics, and
/// Desktop Integration for AppImage builds. When the window is too narrow for both, it shows the list, and the
/// section once one is chosen, with a button to go back.
pub(crate) fn show_preferences_window<F>(
    _parent: &gtk::ApplicationWindow,
    settings: AppSettings,
    on_change: F,
    on_install_desktop_integration: impl Fn() + 'static,
    on_set_default_desktop_application: impl Fn() + 'static,
) where
    F: Fn(String, PreferenceValue) + 'static,
{
    let application=relm4::main_application();
    if let Some(window)=application.windows().into_iter().find(|window|window.widget_name()=="akhsia-preferences") {
        window.present();
        show_requested_section();
        return;
    }
    let on_change: OnChange = Rc::new(on_change);
    let sections = build_sections(
        &settings,
        &on_change,
        Rc::new(on_install_desktop_integration),
        Rc::new(on_set_default_desktop_application),
        is_appimage_build(),
    );
    let dialog = adw::Window::builder()
        .application(&application)
        .title("Preferences")
        .default_width(980)
        .default_height(640)
        .width_request(360)
        .resizable(true)
        .modal(false)
        .build();
    // Application ownership makes this discoverable without coupling its
    // lifetime or window-manager stacking to the main window.
    dialog.set_widget_name("akhsia-preferences");
    // Preferences is independent of both the main and scheduler window families.
    gtk::WindowGroup::new().add_window(&dialog);
    let split = build_split_view(&sections);
    dialog.set_content(Some(&split));
    // Too narrow for the list and a page side by side: one at a time.
    let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        f64::from(COLLAPSE_BELOW_SP),
        adw::LengthUnit::Sp,
    ));
    breakpoint.add_setter(&split, "collapsed", Some(&true.to_value()));
    dialog.add_breakpoint(breakpoint);
    // Escape closes the window, as it did before.
    let keys = gtk::EventControllerKey::new();
    {
        let dialog = dialog.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                dialog.close();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    dialog.add_controller(keys);
    dialog.present();
    show_requested_section();
}

/// Builds the list of sections beside the page of the one that is chosen.
fn build_split_view(sections: &[Section]) -> adw::NavigationSplitView {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .css_classes(["navigation-sidebar"])
        .build();
    // Which group each section is in, counted by the separators. A separator is drawn where the group changes, and
    // not above the first section that is shown, so it stays right while a search leaves some sections out.
    let mut group = 0;
    let group_of: Rc<Vec<usize>> = Rc::new(
        sections
            .iter()
            .map(|section| {
                group += usize::from(section.separator_above);
                group
            })
            .collect(),
    );
    list.set_header_func({
        let group_of = group_of.clone();
        move |row, before| {
            let group = |row: &gtk::ListBoxRow| usize::try_from(row.index()).ok().and_then(|index| group_of.get(index)).copied();
            let starts_group = before.is_some_and(|before| group(before) != group(row));
            row.set_header(starts_group.then(|| gtk::Separator::new(gtk::Orientation::Horizontal)).as_ref());
        }
    });
    for section in sections {
        list.append(&sidebar_row(&section.page));
    }

    let sidebar_header = adw::HeaderBar::new();
    sidebar_header.set_title_widget(Some(&adw::WindowTitle::new("Preferences", "")));
    let search_button = gtk::ToggleButton::builder().icon_name("system-search-symbolic").tooltip_text("Search").build();
    sidebar_header.pack_start(&search_button);
    let search_entry = gtk::SearchEntry::builder().placeholder_text("Search settings").hexpand(true).build();
    let search_bar = gtk::SearchBar::builder().child(&search_entry).build();
    search_bar.connect_entry(&search_entry);
    search_button.bind_property("active", &search_bar, "search-mode-enabled").bidirectional().sync_create().build();
    let sidebar_view = adw::ToolbarView::new();
    sidebar_view.add_top_bar(&sidebar_header);
    sidebar_view.add_top_bar(&search_bar);
    sidebar_view.set_content(Some(&gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).build()));
    let sidebar = adw::NavigationPage::builder().title("Preferences").child(&sidebar_view).build();

    let content_title = adw::WindowTitle::new("", "");
    let content_header = adw::HeaderBar::new();
    content_header.set_title_widget(Some(&content_title));
    let content_view = adw::ToolbarView::new();
    content_view.add_css_class("background");
    content_view.add_top_bar(&content_header);
    // Every page is kept in the stack and one is shown, so that a page keeps where it was scrolled to.
    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::None).vhomogeneous(false).hhomogeneous(true).build();
    for (index, section) in sections.iter().enumerate() {
        stack.add_named(&section.page, Some(&index.to_string()));
    }
    stack.add_named(
        &adw::StatusPage::builder().icon_name("system-search-symbolic").title("No Results Found").description("Try a different search term.").build(),
        Some("none"),
    );
    content_view.set_content(Some(&stack));
    let content = adw::NavigationPage::builder().title("Settings").child(&content_view).build();

    let split = adw::NavigationSplitView::builder()
        .sidebar(&sidebar)
        .content(&content)
        .min_sidebar_width(220.0)
        .max_sidebar_width(300.0)
        .sidebar_width_fraction(0.3)
        .build();

    let pages: Vec<adw::PreferencesPage> = sections.iter().map(|section| section.page.clone()).collect();
    list.connect_row_selected({
        let (stack, content_title, content) = (stack.clone(), content_title.clone(), content.clone());
        move |_, row| {
            let Some(page) = row.and_then(|row| usize::try_from(row.index()).ok()).and_then(|index| pages.get(index)) else {
                return;
            };
            if let Some(row) = row {
                stack.set_visible_child_name(&row.index().to_string());
            }
            content_title.set_title(&page.title());
            content.set_title(&page.title());
            if let Some(row) = row {
                LAST_SECTION.with(|last| last.set(row.index()));
            }
        }
    });
    SELECTOR.with(|selector| {
        let (list, split) = (list.downgrade(), split.downgrade());
        let titles: Vec<String> = sections.iter().map(Section::title).collect();
        *selector.borrow_mut() = Some(Rc::new(move |title: &str| {
            let (Some(list), Some(split)) = (list.upgrade(), split.upgrade()) else { return };
            let Some(index) = titles.iter().position(|other| other == title).and_then(|index| i32::try_from(index).ok()) else { return };
            list.select_row(list.row_at_index(index).as_ref());
            split.set_show_content(true);
        }));
    });
    // A section that was picked shows its page when only one of the two fits.
    list.connect_row_activated({
        let split = split.clone();
        move |_, _| split.set_show_content(true)
    });
    // Searching leaves out the sections with no match, and the settings that do not match within the others.
    let index: Rc<Vec<super::preferences_search::SectionIndex>> =
        Rc::new(sections.iter().map(|section| super::preferences_search::index_section(&section.page)).collect());
    let matching: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(vec![true; sections.len()]));
    list.set_filter_func({
        let matching = matching.clone();
        move |row| usize::try_from(row.index()).ok().and_then(|index| matching.borrow().get(index).copied()).unwrap_or(true)
    });
    search_entry.connect_search_changed({
        let (list, stack, index, matching, content_title, content) =
            (list.clone(), stack.clone(), index.clone(), matching.clone(), content_title.clone(), content.clone());
        move |entry| {
            *matching.borrow_mut() = super::preferences_search::apply_query(&index, &entry.text());
            list.invalidate_filter();
            list.invalidate_headers();
            let chosen = list.selected_row().and_then(|row| usize::try_from(row.index()).ok());
            if chosen.is_some_and(|chosen| matching.borrow().get(chosen).copied().unwrap_or(false)) {
                return;
            }
            // The section that was showing has no match: show the first one that has, or say that none has.
            match matching.borrow().iter().position(|matches| *matches) {
                Some(first) => list.select_row(list.row_at_index(i32::try_from(first).unwrap_or(0)).as_ref()),
                None => {
                    list.unselect_all();
                    stack.set_visible_child_name("none");
                    content_title.set_title("");
                    content.set_title("Search");
                }
            }
        }
    });
    // Leaving the search brings every section back.
    search_bar.connect_search_mode_enabled_notify({
        let search_entry = search_entry.clone();
        move |bar| {
            if !bar.is_search_mode() {
                search_entry.set_text("");
            }
        }
    });
    // Ctrl+F starts a search from anywhere in the window.
    let shortcuts = gtk::ShortcutController::new();
    shortcuts.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("<Control>f"),
        Some(gtk::CallbackAction::new({
            let (search_button, search_entry) = (search_button.clone(), search_entry.clone());
            move |_, _| {
                search_button.set_active(true);
                search_entry.grab_focus();
                gtk::glib::Propagation::Stop.into()
            }
        })),
    ));
    split.add_controller(shortcuts);
    let first = LAST_SECTION.with(std::cell::Cell::get).clamp(0, i32::try_from(sections.len().saturating_sub(1)).unwrap_or(0));
    if let Some(row) = list.row_at_index(first) {
        list.select_row(Some(&row));
    }
    split
}

/// One entry of the sidebar: the icon and the title of a page.
fn sidebar_row(page: &adw::PreferencesPage) -> gtk::ListBoxRow {
    let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).margin_top(10).margin_bottom(10).margin_start(6).margin_end(6).build();
    if let Some(icon) = page.icon_name() {
        line.append(&gtk::Image::from_icon_name(&icon));
    }
    line.append(&gtk::Label::builder().label(page.title()).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
    gtk::ListBoxRow::builder().child(&line).build()
}

/// Builds the Reports preferences page.
fn build_reports_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder().title("Reports").icon_name("document-edit-symbolic").build();
    let group = adw::PreferencesGroup::builder()
        .title("Author Information")
        .description("Used to pre-fill the Author field when creating a new report. The contact is optional.")
        .build();
    group.add(&text_entry_row(
        "Author Name",
        &settings.reports.default_author.name,
        "reports.default_author.name",
        on_change,
    ));
    group.add(&text_entry_row(
        "Author Contact",
        &settings.reports.default_author.contact,
        "reports.default_author.contact",
        on_change,
    ));
    page.add(&group);
    page
}

/// Builds the Appearance page: a theme dropdown followed by sample controls.
fn build_appearance_page(_settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    use crate::windows_theme::{THEMES, apply, theme_index};

    let page = adw::PreferencesPage::builder()
        .title("Appearance")
        .icon_name("applications-graphics-symbolic")
        .build();
    let group = adw::PreferencesGroup::builder()
        .title("Theme")
        .description("Choose how Akhsia's controls look. The change applies immediately.")
        .build();
    let labels: Vec<&str> = THEMES.iter().map(|theme| theme.label).collect();
    let row = adw::ComboRow::builder()
        .title("Visual theme")
        .model(&gtk::StringList::new(&labels))
        .build();
    // Show the theme actually in effect (an AKHSIA_THEME override can differ from the saved one).
    row.set_selected(theme_index(&crate::windows_theme::current_id()) as u32);
    let on_change = on_change.clone();
    row.connect_selected_notify(move |row| {
        let id = THEMES.get(row.selected() as usize).map_or("default", |theme| theme.id);
        apply(id);
        on_change(String::from("appearance.theme"), PreferenceValue::String(id.to_string()));
    });
    group.add(&row);
    page.add(&group);
    page.add(&build_theme_preview());
    page
}

/// Builds a group of inert sample controls so the active theme can be judged at a glance.
/// Builds an inert menu button, including a submenu, so themes can be checked on menus.
fn build_preview_menu_button() -> gtk::MenuButton {
    let sub = gtk::gio::Menu::new();
    sub.append(Some("Accessories"), Some("preview.noop"));
    sub.append(Some("Start-up"), Some("preview.noop"));
    sub.append(Some("Windows Explorer"), Some("preview.noop"));
    let section = gtk::gio::Menu::new();
    section.append(Some("Arrange Icons"), Some("preview.noop"));
    section.append(Some("Paste"), Some("preview.disabled"));
    let menu = gtk::gio::Menu::new();
    menu.append_section(None, &section);
    menu.append_submenu(Some("New"), &sub);
    menu.append(Some("Properties"), Some("preview.noop"));
    let actions = gtk::gio::SimpleActionGroup::new();
    actions.add_action(&gtk::gio::SimpleAction::new("noop", None));
    let disabled = gtk::gio::SimpleAction::new("disabled", None);
    disabled.set_enabled(false);
    actions.add_action(&disabled);
    let button = gtk::MenuButton::builder().label("Menu").menu_model(&menu).build();
    button.insert_action_group("preview", Some(&actions));
    button
}

fn build_theme_preview() -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Preview")
        .description("These controls do nothing; they show how the selected theme draws each kind of widget.")
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.set_widget_name("theme-preview");

    // Buttons.
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.append(&gtk::Button::with_label("Button"));
    let default_button = gtk::Button::with_label("Default");
    default_button.add_css_class("suggested-action");
    buttons.append(&default_button);
    let destructive = gtk::Button::with_label("Delete");
    destructive.add_css_class("destructive-action");
    buttons.append(&destructive);
    let disabled = gtk::Button::with_label("Disabled");
    disabled.set_sensitive(false);
    buttons.append(&disabled);
    let toggle = gtk::ToggleButton::with_label("Toggle");
    toggle.set_active(true);
    buttons.append(&toggle);
    buttons.append(&build_preview_menu_button());
    body.append(&buttons);

    // Checks, radios and a switch.
    let toggles = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let checked = gtk::CheckButton::with_label("Checked");
    checked.set_active(true);
    toggles.append(&checked);
    toggles.append(&gtk::CheckButton::with_label("Unchecked"));
    let radio_on = gtk::CheckButton::with_label("Selected");
    let radio_off = gtk::CheckButton::with_label("Option");
    radio_off.set_group(Some(&radio_on));
    radio_on.set_active(true);
    toggles.append(&radio_on);
    toggles.append(&radio_off);
    let switch = gtk::Switch::new();
    switch.set_active(true);
    switch.set_valign(gtk::Align::Center);
    toggles.append(&switch);
    body.append(&toggles);

    // Text entry, spin button and dropdown.
    let inputs = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let entry = gtk::Entry::new();
    entry.set_text("Text entry");
    entry.set_hexpand(true);
    inputs.append(&entry);
    let spin = gtk::SpinButton::with_range(0.0, 100.0, 1.0);
    spin.set_value(42.0);
    inputs.append(&spin);
    inputs.append(&gtk::DropDown::from_strings(&["First choice", "Second choice", "Third choice"]));
    body.append(&inputs);

    // Slider and progress.
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    scale.set_value(60.0);
    scale.set_draw_value(false);
    body.append(&scale);
    let progress = gtk::ProgressBar::new();
    progress.set_fraction(0.45);
    body.append(&progress);

    // A list and a multi-line text area.
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    for name in ["Sales by Region", "Monthly Summary", "Customer List"] {
        list.append(&gtk::Label::builder().label(name).xalign(0.0).margin_top(4).margin_bottom(4).margin_start(6).build());
    }
    list.select_row(list.row_at_index(1).as_ref());
    let list_frame = gtk::Frame::new(None);
    list_frame.set_child(Some(&list));
    body.append(&list_frame);

    let text = gtk::TextView::new();
    text.buffer().set_text("SELECT region, SUM(amount)\nFROM sales\nGROUP BY region;");
    text.set_top_margin(4);
    text.set_left_margin(6);
    let scrolled = gtk::ScrolledWindow::builder().min_content_height(72).child(&text).build();
    scrolled.add_css_class("frame");
    body.append(&scrolled);

    group.add(&body);
    group
}

/// Builds the Table Layout preferences page.
fn build_table_layout_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let layout = &settings.view.table_layout;
    let page = adw::PreferencesPage::builder().title("Table Layout").icon_name("view-grid-symbolic").build();

    let header = adw::PreferencesGroup::builder().title("Header Style").build();
    header.add(&text_style_row(
        "Custom Header Font",
        "view.table_layout.header.enabled",
        "view.table_layout.header.style",
        &layout.header,
        on_change,
    ));
    page.add(&header);

    let body = adw::PreferencesGroup::builder().title("Body Style").build();
    body.add(&text_style_row(
        "Custom Body Font",
        "view.table_layout.body.enabled",
        "view.table_layout.body.style",
        &layout.body,
        on_change,
    ));
    body.add(&switch_row(
        "Alternate background colors",
        "view.table_layout.alternate_body_background_enabled",
        layout.alternate_body_background_enabled,
        on_change,
    ));
    page.add(&body);

    let minimap = adw::PreferencesGroup::builder().title("Minimap").build();
    minimap.add(&minimap_mode_row(layout.minimap_mode, on_change));
    let (diff_row, sensitivity_row) =
        minimap_diff_rows(layout.minimap_show_diff, layout.minimap_diff_sensitivity, on_change);
    minimap.add(&diff_row);
    minimap.add(&sensitivity_row);
    page.add(&minimap);
    page
}

/// Builds the Desktop Integration preferences page.
fn build_desktop_integration_page(
    settings: &AppSettings,
    on_install_desktop_integration: Rc<dyn Fn()>,
    on_set_default_desktop_application: Rc<dyn Fn()>,
) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder().title("Desktop Integration").icon_name("computer-symbolic").build();
    let group = adw::PreferencesGroup::builder()
        .title("AppImage Desktop Integration")
        .description(gtk::glib::markup_escape_text(&integration_status_text(settings)))
        .build();

    let install = adw::ActionRow::builder().title("Install desktop integration").build();
    let install_button = gtk::Button::with_label("Install");
    install_button.set_valign(gtk::Align::Center);
    install_button.connect_clicked(move |_| on_install_desktop_integration());
    install.add_suffix(&install_button);
    group.add(&install);

    if has_desktop_integration(settings) {
        let default_row = adw::ActionRow::builder().title("Make default app for .akh files").build();
        let default_button = gtk::Button::with_label("Make Default");
        default_button.set_valign(gtk::Align::Center);
        default_button.connect_clicked(move |_| on_set_default_desktop_application());
        default_row.add_suffix(&default_button);
        group.add(&default_row);
    }
    page.add(&group);
    page
}

/// Builds the Windows Integration page of a portable copy: what to register with Windows for the current user.
///
/// Each switch shows what is registered right now, and turning it on or off changes the registry at once. If that
/// fails, the switch goes back and the reason is shown under it.
#[cfg(windows)]
fn build_windows_integration_page() -> adw::PreferencesPage {
    use crate::windows_integration as registration;

    let page = adw::PreferencesPage::builder().title("Windows Integration").icon_name("computer-symbolic").build();
    let group = adw::PreferencesGroup::builder()
        .title("Windows Explorer")
        .description("These are registered for your user account only, and can be turned off again. The installed version does this automatically.")
        .build();

    let thumbnails_available = registration::bundled_thumbnail_dll().is_some();
    let thumbnails_subtitle = if thumbnails_available {
        "Shows the saved preview of a report as the icon of its file."
    } else {
        "Not available: akhsia_thumbnail.dll was not found beside Akhsia.exe."
    };
    let rows = [
        build_registration_row(
            "Show report previews in Explorer",
            thumbnails_subtitle,
            thumbnails_available,
            registration::thumbnails_enabled(),
            registration::set_thumbnails,
        ),
        build_registration_row(
            "Offer Akhsia for .akh files",
            "Adds Akhsia to Open with for report files. Windows keeps your default program; choose Akhsia in Settings to make it the default.",
            true,
            registration::file_type_enabled(),
            registration::set_file_type,
        ),
    ];
    for row in rows {
        group.add(&row);
    }
    page.add(&group);
    page
}

/// One switch that registers something with Windows when it is turned on, and removes it when it is turned off.
#[cfg(windows)]
fn build_registration_row(
    title: &str,
    subtitle: &str,
    available: bool,
    active: bool,
    apply: fn(bool) -> Result<(), String>,
) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).subtitle(subtitle).active(active && available).sensitive(available).build();
    let normal_subtitle = subtitle.to_string();
    // Putting the switch back after a failure must not try to apply the change a second time.
    let reverting = Rc::new(std::cell::Cell::new(false));
    row.connect_active_notify(move |row| {
        if reverting.get() {
            return;
        }
        match apply(row.is_active()) {
            Ok(()) => row.set_subtitle(&normal_subtitle),
            Err(error) => {
                reverting.set(true);
                row.set_active(!row.is_active());
                reverting.set(false);
                row.set_subtitle(&format!("Could not change this: {error}"));
            }
        }
    });
    row
}

/// Builds one text-entry preference row.
fn text_entry_row(title: &str, value: &str, key: &'static str, on_change: &OnChange) -> adw::EntryRow {
    let row = adw::EntryRow::builder().title(title).build();
    row.set_text(value);
    let on_change = on_change.clone();
    row.connect_changed(move |row| {
        on_change(key.to_string(), PreferenceValue::String(row.text().to_string()));
    });
    row
}

/// Builds one boolean preference row.
fn switch_row(title: &str, key: &'static str, active: bool, on_change: &OnChange) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).active(active).build();
    let on_change = on_change.clone();
    row.connect_active_notify(move |row| {
        on_change(key.to_string(), PreferenceValue::Bool(row.is_active()));
    });
    row
}

/// Builds an expandable row with an enable switch whose body holds the font and color controls.
fn text_style_row(
    title: &str,
    enabled_key: &'static str,
    style_key: &'static str,
    preference: &TableTextStylePreference,
    on_change: &OnChange,
) -> adw::ExpanderRow {
    let row = adw::ExpanderRow::builder()
        .title(title)
        .show_enable_switch(true)
        .enable_expansion(preference.enabled)
        .build();

    let style_state = Rc::new(RefCell::new(preference.style.clone()));
    let mut rows = text_style_rows(
        &row,
        preference.style.clone(),
        TextStyleWidgetCapabilities::all(),
        {
            let style_state = style_state.clone();
            let on_change = on_change.clone();
            move |patch| {
                let mut style = style_state.borrow_mut();
                apply_text_style_patch_with_capabilities(
                    &mut style,
                    &patch,
                    TextStyleWidgetCapabilities::all(),
                );
                on_change(style_key.to_string(), PreferenceValue::TextStyle(style.clone()));
            }
        },
    );

    let background_row = color_row("Background color", preference.style.background_color.clone(), {
        let style_state = style_state.clone();
        let on_change = on_change.clone();
        move |color| {
            style_state.borrow_mut().background_color = color;
            on_change(
                style_key.to_string(),
                PreferenceValue::TextStyle(style_state.borrow().clone()),
            );
        }
    });
    rows.push(card_row(&background_row).upcast());
    for body_row in &rows {
        body_row.set_sensitive(preference.enabled);
        row.add_row(body_row);
    }

    let on_change = on_change.clone();
    row.connect_enable_expansion_notify(move |row| {
        // The saved style is kept while disabled, so turning the switch back on restores it.
        for body_row in &rows {
            body_row.set_sensitive(row.enables_expansion());
        }
        on_change(enabled_key.to_string(), PreferenceValue::Bool(row.enables_expansion()));
    });
    row
}

/// Builds one color selector row.
fn color_row(label: &str, current: String, on_change: impl Fn(String) + 'static) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_hexpand(true);

    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    row.append(&label);

    let button = crate::ui::workspace::page_layout::common::color::new_color_button(false);
    button.set_rgba(&rgba_from_hex(&current));
    button.connect_rgba_notify(move |button| {
        on_change(hex_from_rgba(&button.rgba()));
    });
    row.append(&button);
    row
}

/// Builds the minimap type row.
fn minimap_mode_row(current: TableMinimapMode, on_change: &OnChange) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title("Type")
        .model(&gtk::StringList::new(&["Simplified", "True layout"]))
        .build();
    row.set_selected(match current {
        TableMinimapMode::Simplified => 0,
        TableMinimapMode::TrueLayout => 1,
    });
    let on_change = on_change.clone();
    row.connect_selected_notify(move |row| {
        let value = if row.selected() == 1 { TableMinimapMode::TrueLayout } else { TableMinimapMode::Simplified };
        on_change(
            String::from("view.table_layout.minimap_mode"),
            PreferenceValue::TableMinimapMode(value),
        );
    });
    row
}

/// Builds the minimap diff overlay switch and the sensitivity row that follows it.
fn minimap_diff_rows(show_diff: bool, sensitivity: f64, on_change: &OnChange) -> (adw::SwitchRow, adw::ActionRow) {
    let diff_row = adw::SwitchRow::builder()
        .title("Show Diff")
        .subtitle("Highlight bands where the rows change")
        .active(show_diff)
        .build();

    let sensitivity_row = adw::ActionRow::builder().title("Sensitivity").build();
    let scale = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        MINIMAP_DIFF_SENSITIVITY_MIN,
        MINIMAP_DIFF_SENSITIVITY_MAX,
        0.01,
    );
    scale.set_width_request(220);
    scale.set_valign(gtk::Align::Center);
    scale.set_draw_value(false);
    scale.set_value(sensitivity.clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX));
    sensitivity_row.add_suffix(&scale);
    sensitivity_row.set_sensitive(show_diff);

    diff_row.connect_active_notify({
        let (sensitivity_row, on_change) = (sensitivity_row.clone(), on_change.clone());
        move |row| {
            // The sensitivity is still saved while disabled, so turning diffs back on restores
            // the user's previous threshold; only the row's sensitivity changes.
            sensitivity_row.set_sensitive(row.is_active());
            on_change(String::from("view.table_layout.minimap_show_diff"), PreferenceValue::Bool(row.is_active()));
        }
    });
    let on_change = on_change.clone();
    scale.connect_value_changed(move |scale| {
        on_change(
            String::from("view.table_layout.minimap_diff_sensitivity"),
            PreferenceValue::Float(
                scale.value().clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX),
            ),
        );
    });
    (diff_row, sensitivity_row)
}

/// Parses a CSS hex color into a GDK color.
fn rgba_from_hex(value: &str) -> gdk::RGBA {
    gdk::RGBA::parse(value).unwrap_or_else(|_| gdk::RGBA::new(0.0, 0.0, 0.0, 1.0))
}

/// Converts one GDK color into a CSS hex color.
fn hex_from_rgba(value: &gdk::RGBA) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (value.red().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.green().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.blue().clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

/// Adds scheduler settings using the same searchable Adwaita rows as other preferences.
fn build_scheduler_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Scheduler")
        .icon_name("appointment-soon-symbolic")
        .build();
    let group=adw::PreferencesGroup::builder().title("Scheduled Reports").build();
    group.add(&switch_row("Enable scheduler","scheduler.enabled",settings.scheduler.enabled,on_change));
    let row=adw::ActionRow::builder().title("Enable system tray icon").build();
    let controls=gtk::Box::new(gtk::Orientation::Horizontal,10);controls.set_valign(gtk::Align::Center);
    let warning=gtk::Image::from_icon_name("dialog-warning-symbolic");warning.add_css_class("error");warning.set_visible(false);
    let toggle=gtk::Switch::builder().active(settings.scheduler.tray_enabled).valign(gtk::Align::Center).build();
    controls.append(&warning);controls.append(&toggle);row.add_suffix(&controls);row.set_activatable_widget(Some(&toggle));
    update_tray_warning(&warning,toggle.is_active());
    toggle.connect_active_notify({let warning=warning.clone();let on_change=on_change.clone();move |toggle|{on_change("scheduler.tray_enabled".into(),PreferenceValue::Bool(toggle.is_active()));update_tray_warning(&warning,toggle.is_active());}});
    // A tray host may appear/disappear while preferences stays open (for
    // example when the user enables a desktop extension).
    gtk::glib::timeout_add_seconds_local(5,{let warning=warning.downgrade();let toggle=toggle.downgrade();move ||{let (Some(warning),Some(toggle))=(warning.upgrade(),toggle.upgrade()) else{return gtk::glib::ControlFlow::Break};update_tray_warning(&warning,toggle.is_active());gtk::glib::ControlFlow::Continue}});
    group.add(&row);
    group.add(&switch_row("Start Akhsia at login","scheduler.start_at_login",settings.scheduler.start_at_login,on_change));
    page.add(&group);
    page
}
/// Keeps the independently configurable lifecycle notifications enabled by default.
fn build_notifications_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Notifications")
        .icon_name("preferences-system-notifications-symbolic")
        .build();
    let group = adw::PreferencesGroup::builder()
        .title("Scheduled Job Notifications")
        .build();
    for (title, key, value) in [
        (
            "When a scheduled job starts",
            "notifications.job_started",
            settings.notifications.job_started,
        ),
        (
            "When a scheduled job completes",
            "notifications.job_completed",
            settings.notifications.job_completed,
        ),
        (
            "When a scheduled job fails",
            "notifications.job_failed",
            settings.notifications.job_failed,
        ),
    ] {
        group.add(&switch_row(title, key, value, on_change));
    }
    page.add(&group);
    page
}

/// Builds the Analytics page: what may be sent to the developers, which is nothing until the user allows it.
fn build_analytics_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Analytics")
        .icon_name("preferences-system-privacy-symbolic")
        .build();
    let group = adw::PreferencesGroup::builder()
        .title("Analytics")
        .description("Send anonymous analytics and crash reports to the developers so they can fix problems and improve Akhsia. Your name, computer name, reports, queries, connections and files are never included.")
        .build();
    group.add(&switch_row("Send analytics", "analytics.enabled", settings.analytics.enabled, on_change));
    group.add(&analytics_id_row(&settings.analytics.tracking_id, on_change));
    page.add(&group);
    page
}

/// Builds the Updates page: a check that the user can start at any time, the startup check, and what to do when a newer
/// version is found. The status card under the header only appears once a check has been made.
fn build_updates_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Updates")
        .icon_name("software-update-available-symbolic")
        .build();
    let group = adw::PreferencesGroup::builder().title("Updates").build();
    let check_button = gtk::Button::with_label("Check now");
    check_button.set_valign(gtk::Align::Center);
    group.set_header_suffix(Some(&check_button));

    let status = UpdateStatus::new();
    group.add(&status.row);
    group.add(&switch_row(
        "Check for new versions at startup",
        "updates.check_at_startup",
        settings.updates.check_at_startup,
        on_change,
    ));
    group.add(&update_action_row(settings, on_change));
    page.add(&group);

    let install_status = status.clone();
    status.install.connect_clicked(move |_| install_status.install_now());
    check_button.connect_clicked(move |_| status.check_now());
    page
}

/// The choices for when a newer version is found, in the order of the dropdown.
const UPDATE_CHOICES: [(&str, &str); 3] = [
    ("ignore", "Do nothing"),
    ("notify", "Notify"),
    ("install", "Download and install"),
];

/// The dropdown for what to do when a newer version is found. Until the user chooses, it shows the build's default.
fn update_action_row(settings: &AppSettings, on_change: &OnChange) -> adw::ComboRow {
    let labels: Vec<&str> = UPDATE_CHOICES.iter().map(|(_, label)| *label).collect();
    let row = adw::ComboRow::builder()
        .title("When updates are available")
        .model(&gtk::StringList::new(&labels))
        .build();
    let selected = match settings.updates.action() {
        crate::app_settings::UpdateAction::Ignore => 0,
        crate::app_settings::UpdateAction::Notify => 1,
        crate::app_settings::UpdateAction::Install => 2,
    };
    row.set_selected(selected);
    if settings.updates.when_available.is_none() {
        row.set_subtitle(&format!("Default for this build: {}", labels[selected as usize]));
    }
    let on_change = on_change.clone();
    row.connect_selected_notify(move |row| {
        if let Some((id, _)) = UPDATE_CHOICES.get(row.selected() as usize) {
            on_change("updates.when_available".to_string(), PreferenceValue::String((*id).to_string()));
        }
        row.set_subtitle("");
    });
    row
}

/// The status card of the Updates page: what the last check found, or what is being installed.
#[derive(Clone)]
struct UpdateStatus {
    row: adw::ActionRow,
    icon: gtk::Image,
    spinner: gtk::Spinner,
    changelog: gtk::Button,
    install: gtk::Button,
}

impl UpdateStatus {
    fn new() -> Self {
        let row = adw::ActionRow::builder().title("").visible(false).build();
        let icon = gtk::Image::new();
        let spinner = gtk::Spinner::new();
        spinner.set_visible(false);
        let changelog = gtk::Button::builder().label("View changelog").valign(gtk::Align::Center).build();
        changelog.connect_clicked(|_| crate::app_update::open_changelog());
        let install = gtk::Button::builder().label("Download and install").valign(gtk::Align::Center).build();
        install.add_css_class("suggested-action");
        row.add_prefix(&icon);
        row.add_prefix(&spinner);
        row.add_suffix(&changelog);
        row.add_suffix(&install);
        Self { row, icon, spinner, changelog, install }
    }

    fn checking(&self, title: &str) {
        self.row.set_visible(true);
        self.row.set_title(title);
        self.icon.set_visible(false);
        self.spinner.set_visible(true);
        self.spinner.start();
        self.changelog.set_visible(false);
        self.install.set_visible(false);
    }

    fn settle(&self) {
        self.spinner.stop();
        self.spinner.set_visible(false);
        self.icon.set_visible(true);
    }

    fn show(&self, outcome: CheckOutcome) {
        match outcome {
            CheckOutcome::UpToDate => {
                self.settle();
                self.row.set_title("Akhsia is up to date");
                self.icon.set_icon_name(Some("emblem-ok-symbolic"));
                self.changelog.set_visible(false);
                self.install.set_visible(false);
            }
            CheckOutcome::Available(version) => {
                self.settle();
                self.row.set_title(&format!("Version {version} is released"));
                self.icon.set_icon_name(Some("software-update-available-symbolic"));
                self.changelog.set_visible(true);
                self.install.set_visible(true);
            }
            CheckOutcome::Failed(message) => self.failed(&format!("Error checking for updates: {message}")),
        }
    }

    fn failed(&self, text: &str) {
        self.settle();
        self.row.set_title(text);
        self.icon.set_icon_name(Some("dialog-warning-symbolic"));
        self.changelog.set_visible(false);
        self.install.set_visible(false);
    }

    /// Runs a check now, whatever the startup setting, and shows what it finds.
    fn check_now(&self) {
        self.checking("Checking for updates...");
        let (sender, receiver) = mpsc::channel();
        app_update::check_now(move |outcome| {
            let _ = sender.send(outcome);
        });
        let status = self.clone();
        poll_outcomes(receiver, move |outcome| status.show(outcome));
    }

    /// Downloads and installs the newer version. The program exits when the install starts, so only a failure is shown.
    fn install_now(&self) {
        self.checking("Downloading and installing...");
        let (sender, receiver) = mpsc::channel();
        app_update::install_now(move |outcome| {
            let _ = sender.send(outcome);
        });
        let status = self.clone();
        poll_outcomes(receiver, move |outcome| match outcome {
            CheckOutcome::Failed(message) => status.failed(&format!("Error installing the update: {message}")),
            other => status.show(other),
        });
    }
}

/// Calls `apply` with each outcome that arrives, on the main thread, until the check has finished.
fn poll_outcomes(receiver: mpsc::Receiver<CheckOutcome>, apply: impl Fn(CheckOutcome) + 'static) {
    gtk::glib::timeout_add_local(Duration::from_millis(100), move || loop {
        match receiver.try_recv() {
            Ok(outcome) => apply(outcome),
            Err(mpsc::TryRecvError::Empty) => return gtk::glib::ControlFlow::Continue,
            Err(mpsc::TryRecvError::Disconnected) => return gtk::glib::ControlFlow::Break,
        }
    });
}

/// Builds the row that shows the analytics ID and has the button that makes a new one.
fn analytics_id_row(tracking_id: &str, on_change: &OnChange) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title("Analytics ID")
        .subtitle(tracking_id)
        .subtitle_selectable(true)
        .build();
    row.add_css_class("property");
    let button = gtk::Button::builder().label("Generate new Analytics ID").valign(gtk::Align::Center).build();
    button.set_tooltip_text(Some("Reports sent before cannot be linked to the new ID"));
    {
        let (row, on_change) = (row.clone(), on_change.clone());
        button.connect_clicked(move |button| {
            let parent = button.root().and_then(|root| root.downcast::<gtk::Window>().ok());
            let (row, on_change) = (row.clone(), on_change.clone());
            let dialog = crate::ui::confirmation_dialog::build_confirmation(
                parent.as_ref(),
                "Generate a new Analytics ID?",
                "Reports sent from now on cannot be linked to the ones sent with the old ID.",
                "Generate",
                false,
                move || use_new_analytics_id(&row, &on_change),
                || {},
            );
            dialog.window.present();
        });
    }
    row.add_suffix(&button);
    row
}

/// Makes a new analytics ID, shows it and passes it on.
fn use_new_analytics_id(row: &adw::ActionRow, on_change: &OnChange) {
    let id = crate::app_settings::AnalyticsSettings::new_tracking_id();
    row.set_subtitle(&id);
    on_change("analytics.tracking_id".to_string(), PreferenceValue::String(id));
}

/// Warns only for an enabled tray preference, using the same host check as tray creation.
fn update_tray_warning(icon:&gtk::Image,enabled:bool){
    let error=enabled.then(crate::system_tray::support_error).flatten();
    icon.set_tooltip_text(error.as_deref());icon.set_visible(error.is_some());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finds the first switch row below a widget.
    fn first_switch(widget: &gtk::Widget) -> Option<adw::SwitchRow> {
        if let Ok(row) = widget.clone().downcast::<adw::SwitchRow>() {
            return Some(row);
        }
        let mut child = widget.first_child();
        while let Some(next) = child {
            if let Some(found) = first_switch(&next) {
                return Some(found);
            }
            child = next.next_sibling();
        }
        None
    }

    fn sections_for(appimage: bool) -> Vec<Section> {
        let on_change: OnChange = Rc::new(|_, _| {});
        build_sections(&AppSettings::default(), &on_change, Rc::new(|| {}), Rc::new(|| {}), appimage)
    }

    #[gtk::test]
    fn the_sidebar_lists_the_sections_in_groups() {
        let sections = sections_for(false);
        let titles: Vec<String> = sections.iter().map(Section::title).collect();
        // Appearance (the Windows themes) is listed only on Windows, in the group of the report settings.
        let mut expected_titles = vec!["Reports", "Table Layout", "Formats"];
        let mut expected_separators = vec![false, false, false];
        if cfg!(windows) {
            expected_titles.push("Appearance");
            expected_separators.push(false);
        }
        expected_titles.extend(["Scheduler", "Notifications", "Updates", "Analytics"]);
        expected_separators.extend([true, false, true, true]);
        assert_eq!(titles, expected_titles);
        let separators: Vec<bool> = sections.iter().map(|section| section.separator_above).collect();
        assert_eq!(separators, expected_separators, "a separator starts each group but the first");
    }

    #[gtk::test]
    fn desktop_integration_is_listed_only_for_appimage_builds() {
        assert!(!sections_for(false).iter().any(|section| section.title() == "Desktop Integration"));
        let sections = sections_for(true);
        assert_eq!(sections.last().map(Section::title).as_deref(), Some("Desktop Integration"));
        assert!(sections.last().is_some_and(|section| section.separator_above));
    }

    #[gtk::test]
    fn choosing_a_section_shows_its_page_and_its_title() {
        LAST_SECTION.with(|last| last.set(0));
        let sections = sections_for(false);
        let split = build_split_view(&sections);
        let sidebar = split.sidebar().expect("a sidebar");
        let content = split.content().expect("a page");
        assert_eq!(content.title(), "Reports", "the first section is shown at first");

        let list = first_list(sidebar.upcast_ref()).expect("the list of sections");
        // Analytics is the last section before Desktop Integration, which only AppImage builds list.
        let analytics = i32::try_from(sections.len()).expect("a few sections") - 1;
        list.select_row(list.row_at_index(analytics).as_ref());
        assert_eq!(content.title(), "Analytics");
        assert_eq!(LAST_SECTION.with(std::cell::Cell::get), analytics, "the section is remembered for the next time");

        // Opened again, the window starts where it was left.
        let again = build_split_view(&sections_for(false));
        assert_eq!(again.content().expect("a page").title(), "Analytics");
        LAST_SECTION.with(|last| last.set(0));
    }

    /// How many switch rows below a widget are shown.
    fn shown_switches(widget: &gtk::Widget) -> usize {
        let mut count = usize::from(widget.clone().downcast::<adw::SwitchRow>().is_ok() && widget.is_visible());
        let mut child = widget.first_child();
        while let Some(next) = child {
            count += shown_switches(&next);
            child = next.next_sibling();
        }
        count
    }

    #[gtk::test]
    fn a_search_leaves_out_the_sections_and_settings_that_do_not_match() {
        let sections = sections_for(false);
        let index: Vec<_> = sections.iter().map(|section| super::super::preferences_search::index_section(&section.page)).collect();
        let notifications = sections.iter().position(|section| section.title() == "Notifications").expect("a section");
        let matching = |query: &str| super::super::preferences_search::apply_query(&index, query);

        assert!(matching("").iter().all(|matches| *matches), "nothing is left out without a search");
        assert!(matching("zzzz").iter().all(|matches| !*matches), "nothing matches nonsense");

        // The name of a section shows all of it.
        let by_name = matching("notifications");
        assert_eq!(by_name.iter().filter(|matches| **matches).count(), 1);
        assert!(by_name[notifications]);
        assert_eq!(shown_switches(sections[notifications].page.upcast_ref()), 3);

        // A word in a setting shows that setting and no other in its section, whatever the case.
        let by_row = matching("COMPLETES");
        assert!(by_row[notifications]);
        assert_eq!(shown_switches(sections[notifications].page.upcast_ref()), 1);

        // Clearing the search shows everything again.
        assert!(matching("  ").iter().all(|matches| *matches));
        assert_eq!(shown_switches(sections[notifications].page.upcast_ref()), 3);
    }

    /// Finds the first list box below a widget.
    fn first_list(widget: &gtk::Widget) -> Option<gtk::ListBox> {
        if let Ok(list) = widget.clone().downcast::<gtk::ListBox>() {
            return Some(list);
        }
        let mut child = widget.first_child();
        while let Some(next) = child {
            if let Some(found) = first_list(&next) {
                return Some(found);
            }
            child = next.next_sibling();
        }
        None
    }

    #[gtk::test]
    fn analytics_start_off_and_turning_them_on_is_passed_on() {
        let asked: Rc<RefCell<Vec<(String, PreferenceValue)>>> = Rc::default();
        let on_change: OnChange = {
            let asked = asked.clone();
            Rc::new(move |key, value| asked.borrow_mut().push((key, value)))
        };
        let page = build_analytics_page(&AppSettings::default(), &on_change);
        let row = first_switch(page.upcast_ref()).expect("a switch");
        assert_eq!(row.title(), "Send analytics");
        assert!(!row.is_active(), "nothing is sent until the user says so");
        row.set_active(true);
        assert_eq!(*asked.borrow(), vec![("analytics.enabled".to_string(), PreferenceValue::Bool(true))]);
        let mut allowed = AppSettings::default();
        allowed.analytics.enabled = true;
        let page = build_analytics_page(&allowed, &on_change);
        assert!(first_switch(page.upcast_ref()).expect("a switch").is_active(), "and it shows what was chosen");
    }

    #[gtk::test]
    fn the_analytics_id_is_shown_and_a_new_one_is_shown_and_passed_on() {
        let asked: Rc<RefCell<Vec<(String, PreferenceValue)>>> = Rc::default();
        let on_change: OnChange = {
            let asked = asked.clone();
            Rc::new(move |key, value| asked.borrow_mut().push((key, value)))
        };
        let old = "5b0c9a52-0d5e-4d1e-9a3f-0a7b1c2d3e4f";
        let row = analytics_id_row(old, &on_change);
        assert_eq!(row.title(), "Analytics ID");
        assert_eq!(row.subtitle().as_deref(), Some(old));
        use_new_analytics_id(&row, &on_change);
        let shown = row.subtitle().unwrap().to_string();
        assert_ne!(shown, old);
        assert!(uuid::Uuid::parse_str(&shown).is_ok());
        assert_eq!(*asked.borrow(), vec![("analytics.tracking_id".to_string(), PreferenceValue::String(shown))]);
    }
}
