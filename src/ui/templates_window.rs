//! The Manage Templates window: the user's templates as large thumbnails, which can be sorted,
//! filtered by page size and searched, deleted, or shown in the folder.
//!
//! It is a separate window that does not block the main one. There is only ever one; opening it
//! again raises it. Saving a template can ask it to reveal the new template: the export dialog
//! calls `open` with the template's path, and the window refreshes, selects that card and scrolls
//! to it. A watcher on the templates folder keeps the list current when files are added, removed
//! or changed from outside.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use relm4::gtk::{self, gdk, gio, glib, prelude::*};

use crate::template_storage::{
    TemplateEntry, TemplateSummary, clone_template, delete_template, is_landscape, list_templates, page_size_name, templates_dir,
};
use crate::ui::confirmation_dialog::{build_delete_dialog};
use adw::prelude::*;

/// How wide a thumbnail is shown, in pixels.
const THUMBNAIL_WIDTH_PX: i32 = 220;
/// The filter entry that shows every page size.
const ALL_SIZES: &str = "All sizes";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SortOrder {
    Name,
    LastUpdated,
}

/// The templates that pass a search and a page size filter, in the order asked for. Templates that
/// could not be read are shown last, and only when nothing is filtering.
pub(crate) fn visible_entries<'a>(
    entries: &'a [TemplateEntry],
    search: &str,
    size: Option<&str>,
    newest_first: bool,
) -> Vec<&'a TemplateEntry> {
    let search = search.trim().to_lowercase();
    let filtering = !search.is_empty() || size.is_some();
    let mut shown: Vec<&TemplateEntry> = entries
        .iter()
        .filter(|entry| match &entry.summary {
            Ok(summary) => {
                let matches_search = search.is_empty()
                    || summary.title.to_lowercase().contains(&search)
                    || summary.description.to_lowercase().contains(&search)
                    || summary.author.as_deref().is_some_and(|author| author.to_lowercase().contains(&search));
                let matches_size = size.is_none_or(|wanted| page_size_name(summary.page_size_points) == wanted);
                matches_search && matches_size
            }
            Err(_) => !filtering,
        })
        .collect();
    if newest_first {
        shown.sort_by(|a, b| match (&a.summary, &b.summary) {
            (Ok(a_summary), Ok(b_summary)) => b_summary.updated_ms.cmp(&a_summary.updated_ms),
            (Ok(_), Err(_)) => std::cmp::Ordering::Less,
            (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
            (Err(_), Err(_)) => std::cmp::Ordering::Equal,
        });
    }
    shown
}

/// The distinct page sizes of the templates, in order of first use, for the filter.
pub(crate) fn page_sizes(entries: &[TemplateEntry]) -> Vec<String> {
    let mut sizes: Vec<String> = Vec::new();
    for summary in entries.iter().filter_map(|entry| entry.summary.as_ref().ok()) {
        let name = page_size_name(summary.page_size_points);
        if !sizes.contains(&name) {
            sizes.push(name);
        }
    }
    sizes.sort();
    sizes
}

thread_local! {
    /// The one Manage Templates window, while it is open.
    static WINDOW: RefCell<Option<Rc<TemplatesWindow>>> = const { RefCell::new(None) };
}

/// Opens the Manage Templates window, or raises it when it is open. With `reveal` the template at
/// that path is selected and scrolled into view.
pub(crate) fn open(parent: Option<&gtk::Window>, reveal: Option<&Path>) {
    let existing = WINDOW.with(|slot| slot.borrow().clone());
    let manager = existing.unwrap_or_else(|| {
        let manager = TemplatesWindow::build(parent);
        WINDOW.with(|slot| *slot.borrow_mut() = Some(manager.clone()));
        manager
    });
    manager.reload();
    if let Some(path) = reveal {
        manager.reveal(path);
    }
    manager.window.present();
}

struct TemplatesWindow {
    window: gtk::Window,
    folder: PathBuf,
    search: gtk::SearchEntry,
    sort: gtk::DropDown,
    size_filter: gtk::DropDown,
    size_model: gtk::StringList,
    flow: gtk::FlowBox,
    stack: gtk::Stack,
    empty_note: gtk::Label,
    status: gtk::Label,
    delete_button: gtk::Button,
    edit_button: gtk::Button,
    new_button: gtk::Button,
    entries: RefCell<Vec<TemplateEntry>>,
    /// The paths of the cards shown, in the order of the cards.
    shown: RefCell<Vec<PathBuf>>,
    /// While the size filter is being rebuilt, its changes are not filters.
    rebuilding_sizes: Cell<bool>,
    reload_pending: Cell<bool>,
    monitor: RefCell<Option<gio::FileMonitor>>,
}

/// A template's thumbnail as a cairo surface, to be drawn scaled into a card.
pub(crate) fn thumbnail_surface(summary: &TemplateSummary) -> Option<gtk::cairo::ImageSurface> {
    let thumbnail = summary.thumbnail.as_ref()?;
    let bytes = glib::base64_decode(&thumbnail.data_base64);
    let decoded = crate::image_support::decode_image_bytes(&bytes, &thumbnail.mime_type, None).ok()?;
    // Cairo wants premultiplied pixels in the machine's byte order: B, G, R, A on little-endian.
    let mut pixels = Vec::with_capacity(decoded.rgba.len());
    for pixel in decoded.rgba.chunks_exact(4) {
        let alpha = u32::from(pixel[3]);
        let premultiply = |channel: u8| ((u32::from(channel) * alpha + 127) / 255) as u8;
        let (r, g, b) = (premultiply(pixel[0]), premultiply(pixel[1]), premultiply(pixel[2]));
        if cfg!(target_endian = "little") {
            pixels.extend_from_slice(&[b, g, r, pixel[3]]);
        } else {
            pixels.extend_from_slice(&[pixel[3], r, g, b]);
        }
    }
    gtk::cairo::ImageSurface::create_for_data(
        pixels,
        gtk::cairo::Format::ARgb32,
        decoded.width as i32,
        decoded.height as i32,
        decoded.width as i32 * 4,
    )
    .ok()
}

/// A drawing area of a fixed size that shows a thumbnail scaled to fit, centered.
pub(crate) fn thumbnail_area(surface: Option<gtk::cairo::ImageSurface>, width_px: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(width_px);
    area.set_content_height((f64::from(width_px) * 1.3) as i32);
    area.set_halign(gtk::Align::Center);
    area.set_draw_func(move |_, cr, width, height| {
        let (width, height) = (f64::from(width), f64::from(height));
        let Some(surface) = &surface else {
            return;
        };
        let (image_width, image_height) = (f64::from(surface.width()), f64::from(surface.height()));
        let scale = (width / image_width).min(height / image_height);
        cr.translate((width - image_width * scale) / 2.0, (height - image_height * scale) / 2.0);
        cr.scale(scale, scale);
        let pattern = gtk::cairo::SurfacePattern::create(surface);
        pattern.set_filter(gtk::cairo::Filter::Best);
        let _ = cr.set_source(&pattern);
        let _ = cr.paint();
    });
    area
}

/// The date of a time in milliseconds since the epoch, in the user's time zone.
fn date_text(milliseconds: u64) -> String {
    glib::DateTime::from_unix_local((milliseconds / 1000) as i64)
        .ok()
        .and_then(|date| date.format("%Y-%m-%d").ok())
        .map_or_else(String::new, |text| text.to_string())
}

fn dim_label(text: &str, css: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.add_css_class("dim-label");
    label.add_css_class(css);
    label
}

/// One card: the thumbnail, the title, the description and a line of details.
/// The class a card carries while it is the selected one, as on the page set list.
const SELECTED_CARD_CLASS: &str = "page-set-card-selected";

fn build_card(entry: &TemplateEntry) -> gtk::Box {
    // The card is styled like a card of the page set list (the application's stylesheet draws its
    // rounded background, hover colour and selection ring); its contents sit inside it.
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.add_css_class("page-set-card");
    outer.set_margin_top(4);
    outer.set_margin_bottom(4);
    outer.set_margin_start(4);
    outer.set_margin_end(4);
    let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
    card.set_margin_top(10);
    card.set_margin_bottom(10);
    card.set_margin_start(10);
    card.set_margin_end(10);
    card.set_size_request(THUMBNAIL_WIDTH_PX, -1);
    outer.append(&card);

    match &entry.summary {
        Ok(summary) => {
            let frame = gtk::Frame::new(None);
            frame.set_child(Some(&thumbnail_area(thumbnail_surface(summary), THUMBNAIL_WIDTH_PX)));
            card.append(&frame);

            let title = gtk::Label::new(Some(&summary.title));
            title.add_css_class("heading");
            title.set_xalign(0.0);
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            card.append(&title);
            if !summary.description.trim().is_empty() {
                let description = dim_label(&summary.description.replace('\n', " "), "caption");
                description.set_lines(2);
                description.set_max_width_chars(28);
                card.append(&description);
            }
            let orientation = if is_landscape(summary.page_size_points) { "landscape" } else { "portrait" };
            let mut details = format!("{}, {orientation}", page_size_name(summary.page_size_points));
            let updated = date_text(summary.updated_ms);
            if !updated.is_empty() {
                details.push_str(&format!(" \u{b7} Updated {updated}"));
            }
            card.append(&dim_label(&details, "caption"));
            if let Some(author) = summary.author.as_deref().filter(|author| !author.is_empty()) {
                card.append(&dim_label(&format!("By {author}"), "caption"));
            }
            card.set_tooltip_text(Some(&entry.path.display().to_string()));
        }
        Err(message) => {
            let icon = gtk::Image::from_icon_name("dialog-warning-symbolic");
            icon.set_pixel_size(48);
            icon.set_margin_top(40);
            card.append(&icon);
            let name = entry.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let title = gtk::Label::new(Some(&name));
            title.add_css_class("heading");
            title.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            card.append(&title);
            let reason = dim_label(message, "caption");
            reason.set_lines(4);
            reason.set_max_width_chars(28);
            card.append(&reason);
            card.set_tooltip_text(Some(message));
        }
    }
    outer.set_tooltip_text(card.tooltip_text().as_deref());
    outer
}

impl TemplatesWindow {
    fn build(parent: Option<&gtk::Window>) -> Rc<Self> {
        let folder = templates_dir().unwrap_or_else(|_| PathBuf::from("templates"));
        let window = gtk::Window::new();
        window.set_title(Some("Manage Templates"));
        window.set_default_size(1000, 720);
        // Not transient: GNOME keeps a transient window above its parent, and this one is meant to
        // be moved around freely beside the main window.
        let _ = parent;

        let search = gtk::SearchEntry::new();
        search.set_placeholder_text(Some("Search templates"));
        search.set_hexpand(true);
        let sort = gtk::DropDown::from_strings(&["Name", "Last updated"]);
        sort.set_tooltip_text(Some("Sort by"));
        let size_model = gtk::StringList::new(&[ALL_SIZES]);
        let size_filter = gtk::DropDown::new(Some(size_model.clone()), gtk::Expression::NONE);
        size_filter.set_tooltip_text(Some("Show one page size"));
        let folder_button = gtk::Button::with_label("Open Folder");
        folder_button.set_tooltip_text(Some("Show the templates folder"));
        let new_button = gtk::Button::with_label("New Template");
        new_button.set_tooltip_text(Some("Create a template from a blank page or another template"));
        let edit_button = gtk::Button::with_label("Edit");
        edit_button.set_tooltip_text(Some("Open the selected template in an editor window"));
        edit_button.set_sensitive(false);
        let delete_button = gtk::Button::with_label("Delete");
        delete_button.add_css_class("destructive-action");
        delete_button.set_sensitive(false);

        let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        toolbar.set_margin_top(10);
        toolbar.set_margin_bottom(10);
        toolbar.set_margin_start(12);
        toolbar.set_margin_end(12);
        toolbar.append(&search);
        toolbar.append(&gtk::Label::new(Some("Sort")));
        toolbar.append(&sort);
        toolbar.append(&size_filter);
        toolbar.append(&new_button);
        toolbar.append(&edit_button);
        toolbar.append(&folder_button);
        toolbar.append(&delete_button);

        let flow = gtk::FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::Single);
        // A single click only selects a card; opening it takes a double click or Enter.
        flow.set_activate_on_single_click(false);
        flow.set_homogeneous(true);
        flow.set_min_children_per_line(1);
        flow.set_max_children_per_line(8);
        flow.set_row_spacing(8);
        flow.set_column_spacing(8);
        flow.set_valign(gtk::Align::Start);
        flow.set_margin_start(8);
        flow.set_margin_end(8);
        flow.set_margin_bottom(8);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_child(Some(&flow));
        scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroller.set_vexpand(true);

        let empty_note = gtk::Label::new(None);
        empty_note.set_wrap(true);
        empty_note.set_justify(gtk::Justification::Center);
        empty_note.add_css_class("dim-label");
        empty_note.set_vexpand(true);
        empty_note.set_valign(gtk::Align::Center);
        let stack = gtk::Stack::new();
        stack.add_named(&scroller, Some("cards"));
        stack.add_named(&empty_note, Some("empty"));
        stack.set_vexpand(true);

        let status = gtk::Label::new(None);
        status.add_css_class("dim-label");
        status.set_xalign(0.0);
        status.set_margin_start(12);
        status.set_margin_bottom(8);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&toolbar);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&stack);
        body.append(&status);
        window.set_child(Some(&body));

        let manager = Rc::new(Self {
            window: window.clone(),
            folder,
            search,
            sort,
            size_filter,
            size_model,
            flow,
            stack,
            empty_note,
            status,
            delete_button,
            edit_button,
            new_button,
            entries: RefCell::new(Vec::new()),
            shown: RefCell::new(Vec::new()),
            rebuilding_sizes: Cell::new(false),
            reload_pending: Cell::new(false),
            monitor: RefCell::new(None),
        });
        manager.wire(&folder_button);
        manager.watch_folder();
        manager
    }

    fn wire(self: &Rc<Self>, folder_button: &gtk::Button) {
        let weak = Rc::downgrade(self);
        let rebuild = move || {
            if let Some(manager) = weak.upgrade() {
                manager.rebuild_cards();
            }
        };
        {
            let rebuild = rebuild.clone();
            self.search.connect_search_changed(move |_| rebuild());
        }
        {
            let rebuild = rebuild.clone();
            self.sort.connect_selected_notify(move |_| rebuild());
        }
        {
            let weak = Rc::downgrade(self);
            self.size_filter.connect_selected_notify(move |_| {
                if let Some(manager) = weak.upgrade() {
                    if !manager.rebuilding_sizes.get() {
                        manager.rebuild_cards();
                    }
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.flow.connect_selected_children_changed(move |_| {
                if let Some(manager) = weak.upgrade() {
                    let selected = manager.selected_path().is_some();
                    manager.delete_button.set_sensitive(selected);
                    manager.edit_button.set_sensitive(selected);
                    manager.show_selection();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.edit_button.connect_clicked(move |_| {
                if let Some(manager) = weak.upgrade() {
                    manager.edit_selected();
                }
            });
        }
        {
            // Double-clicking a card, or pressing Enter on it, opens it.
            let weak = Rc::downgrade(self);
            self.flow.connect_child_activated(move |_, _| {
                if let Some(manager) = weak.upgrade() {
                    manager.edit_selected();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.new_button.connect_clicked(move |_| {
                if let Some(manager) = weak.upgrade() {
                    crate::ui::template_editor_window::open(
                        Some(&manager.window),
                        crate::ui::template_editor_window::TemplateSource::New,
                    );
                }
            });
        }
        {
            let folder = self.folder.clone();
            folder_button.connect_clicked(move |_| {
                let _ = std::fs::create_dir_all(&folder);
                let uri = gio::File::for_path(&folder).uri();
                let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.delete_button.connect_clicked(move |_| {
                if let Some(manager) = weak.upgrade() {
                    manager.confirm_delete();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    if let Some(manager) = weak.upgrade() {
                        manager.window.close();
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            self.window.add_controller(keys);
        }
        // Right-clicking a card selects it and offers what can be done with it.
        {
            let group = gio::SimpleActionGroup::new();
            let add = |name: &str, run: fn(&Rc<TemplatesWindow>)| {
                let action = gio::SimpleAction::new(name, None);
                let weak = Rc::downgrade(self);
                action.connect_activate(move |_, _| {
                    if let Some(manager) = weak.upgrade() {
                        run(&manager);
                    }
                });
                group.add_action(&action);
            };
            add("edit", |manager| manager.edit_selected());
            add("clone", |manager| manager.clone_selected());
            add("delete", |manager| manager.confirm_delete());
            // The menu is attached to the window, so that is where it looks for its actions.
            self.window.insert_action_group("card", Some(&group));
            let menu = gio::Menu::new();
            menu.append(Some("Edit"), Some("card.edit"));
            menu.append(Some("Clone"), Some("card.clone"));
            menu.append(Some("Delete"), Some("card.delete"));
            // The menu is attached to the window and goes when it is closed. It must not be a child
            // of the grid or of a card: choosing Clone or Delete rebuilds the cards while the menu
            // is still closing.
            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_SECONDARY);
            {
                let weak = Rc::downgrade(self);
                click.connect_pressed(move |_, _, x, y| {
                    let Some(manager) = weak.upgrade() else { return };
                    let Some(child) = manager.flow.child_at_pos(x as i32, y as i32) else { return };
                    manager.flow.select_child(&child);
                    let popover = gtk::PopoverMenu::from_model(Some(&menu));
                    popover.set_parent(&manager.window);
                    popover.set_has_arrow(false);
                    popover.set_halign(gtk::Align::Start);
                    let (local_x, local_y) = manager.flow.translate_coordinates(&manager.window, x, y).unwrap_or((x, y));
                    popover.set_pointing_to(Some(&gdk::Rectangle::new(local_x as i32, local_y as i32, 1, 1)));
                    popover.connect_closed(|popover| {
                        let popover = popover.clone();
                        glib::idle_add_local_once(move || popover.unparent());
                    });
                    popover.popup();
                });
            }
            self.flow.add_controller(click);
        }
        // Closing the window lets the next open build a fresh one.
        self.window.connect_close_request(|_| {
            WINDOW.with(|slot| slot.borrow_mut().take());
            glib::Propagation::Proceed
        });
    }

    /// Watches the folder, so a template added, removed or changed from outside shows up.
    fn watch_folder(self: &Rc<Self>) {
        let _ = std::fs::create_dir_all(&self.folder);
        let monitor = gio::File::for_path(&self.folder)
            .monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
            .ok();
        if let Some(monitor) = &monitor {
            let weak = Rc::downgrade(self);
            monitor.connect_changed(move |_, _, _, _| {
                let Some(manager) = weak.upgrade() else {
                    return;
                };
                // A save writes several files in a moment; one refresh follows the last change.
                if manager.reload_pending.replace(true) {
                    return;
                }
                let weak = Rc::downgrade(&manager);
                glib::timeout_add_local_once(Duration::from_millis(300), move || {
                    if let Some(manager) = weak.upgrade() {
                        manager.reload_pending.set(false);
                        manager.reload();
                    }
                });
            });
        }
        *self.monitor.borrow_mut() = monitor;
    }

    /// Makes a copy of the selected template, titled with " (Copy <n>)", and selects it.
    fn clone_selected(self: &Rc<Self>) {
        let Some(path) = self.selected_path() else { return };
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as u64);
        match clone_template(&self.folder, &path, now_ms) {
            Ok(copy) => {
                self.reload();
                self.reveal(&copy);
            }
            Err(message) => crate::ui::template_editor_window::show_message(
                Some(&self.window),
                "The template could not be cloned",
                &message,
            ),
        }
    }

    /// Draws the selected card the way the page set list draws its selected card.
    fn show_selection(&self) {
        let mut child = self.flow.first_child();
        while let Some(flow_child) = child {
            if let Some(card) = flow_child.downcast_ref::<gtk::FlowBoxChild>().and_then(|flow_child| flow_child.child()) {
                if flow_child.downcast_ref::<gtk::FlowBoxChild>().is_some_and(|flow_child| flow_child.is_selected()) {
                    card.add_css_class(SELECTED_CARD_CLASS);
                } else {
                    card.remove_css_class(SELECTED_CARD_CLASS);
                }
            }
            child = flow_child.next_sibling();
        }
    }

    /// Opens the selected template in an editor window.
    fn edit_selected(&self) {
        if let Some(path) = self.selected_path() {
            crate::ui::template_editor_window::open(
                Some(&self.window),
                crate::ui::template_editor_window::TemplateSource::Existing(path),
            );
        }
    }

    fn sort_newest_first(&self) -> bool {
        self.sort.selected() == 1
    }

    fn selected_size(&self) -> Option<String> {
        let index = self.size_filter.selected();
        (index > 0).then(|| self.size_model.string(index).map(|text| text.to_string())).flatten()
    }

    /// Reads the folder again and shows it.
    fn reload(&self) {
        let selected = self.selected_path();
        *self.entries.borrow_mut() = list_templates(&self.folder);

        // The size filter lists the sizes that exist now, keeping the choice when it still does.
        let wanted = self.selected_size();
        let sizes = page_sizes(&self.entries.borrow());
        self.rebuilding_sizes.set(true);
        self.size_model.splice(0, self.size_model.n_items(), &[ALL_SIZES]);
        for size in &sizes {
            self.size_model.append(size);
        }
        let position = wanted.and_then(|wanted| sizes.iter().position(|size| *size == wanted)).map_or(0, |index| index as u32 + 1);
        self.size_filter.set_selected(position);
        self.rebuilding_sizes.set(false);

        self.rebuild_cards();
        if let Some(path) = selected {
            self.select_path(&path);
        }
    }

    /// Fills the cards from the templates, by the search, the size filter and the sort order.
    fn rebuild_cards(&self) {
        while let Some(child) = self.flow.first_child() {
            self.flow.remove(&child);
        }
        let entries = self.entries.borrow();
        let size = self.selected_size();
        let search = self.search.text();
        let visible = visible_entries(&entries, search.as_str(), size.as_deref(), self.sort_newest_first());

        let mut shown = Vec::new();
        for entry in &visible {
            self.flow.append(&build_card(entry));
            shown.push(entry.path.clone());
        }
        *self.shown.borrow_mut() = shown;

        let total = entries.len();
        if total == 0 {
            self.empty_note.set_text(
                "No templates yet.\n\nChoose New Template, or use \u{201c}Save As Template\u{201d} on a page set.",
            );
            self.stack.set_visible_child_name("empty");
        } else if visible.is_empty() {
            self.empty_note.set_text("No templates match.");
            self.stack.set_visible_child_name("empty");
        } else {
            self.stack.set_visible_child_name("cards");
        }
        self.status.set_text(&if total == visible.len() {
            format!("{total} {}", if total == 1 { "template" } else { "templates" })
        } else {
            format!("{} of {total} templates", visible.len())
        });
        self.delete_button.set_sensitive(false);
    }

    fn selected_path(&self) -> Option<PathBuf> {
        let child = self.flow.selected_children().into_iter().next()?;
        self.shown.borrow().get(usize::try_from(child.index()).ok()?).cloned()
    }

    fn select_path(&self, path: &Path) {
        let position = self.shown.borrow().iter().position(|shown| shown == path);
        if let Some(child) = position.and_then(|index| self.flow.child_at_index(index as i32)) {
            self.flow.select_child(&child);
            child.grab_focus();
        }
    }

    /// Selects a template and scrolls to it, clearing a search or filter that hides it.
    fn reveal(&self, path: &Path) {
        if !self.shown.borrow().iter().any(|shown| shown == path) {
            self.search.set_text("");
            self.size_filter.set_selected(0);
            self.rebuild_cards();
        }
        self.select_path(path);
    }

    /// Confirms permanent removal of the selected template file, preserving reports made from it.
    fn confirm_delete(self: &Rc<Self>) {
        let Some(path) = self.selected_path() else {
            return;
        };
        let name = self
            .entries
            .borrow()
            .iter()
            .find(|entry| entry.path == path)
            .and_then(|entry| entry.summary.as_ref().ok().map(|summary| summary.title.clone()))
            .or_else(|| path.file_name().map(|name| name.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let weak = Rc::downgrade(self);
        let dialog = build_delete_dialog(
            "template", &name, move || {
                if let Err(message) = delete_template(&path) {
                    eprintln!("{message}");
                }
                if let Some(manager) = weak.upgrade() {
                    manager.reload();
                }
            },
        );
        dialog.alert.set_body("The template file will be deleted from the templates folder. Reports made from it will not be changed.\n\nThis action cannot be undone.");
        dialog.window.set_transient_for(Some(&self.window));
        dialog.window.present();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A single click on a card only selects it; opening the editor takes a double click or Enter.
    #[gtk::test]
    fn a_single_click_on_a_card_selects_it_without_opening_it() {
        let manager = TemplatesWindow::build(None);
        assert!(!manager.flow.activates_on_single_click());
        assert_eq!(manager.flow.selection_mode(), gtk::SelectionMode::Single);
    }

    /// The selected card is drawn like the selected card of the page set list, and only that one.
    #[gtk::test]
    fn the_selected_card_is_drawn_like_the_selected_page_set_card() {
        let manager = TemplatesWindow::build(None);
        *manager.entries.borrow_mut() = vec![
            entry("Alpha", "", None, (612.0, 792.0), 1),
            entry("Beta", "", None, (612.0, 792.0), 2),
        ];
        manager.rebuild_cards();
        let card = |index: i32| {
            manager.flow.child_at_index(index).and_then(|child| child.child()).expect("a card")
        };
        for index in 0..2 {
            assert!(card(index).has_css_class("page-set-card"));
            assert!(!card(index).has_css_class(SELECTED_CARD_CLASS), "nothing is selected yet");
        }
        manager.flow.select_child(&manager.flow.child_at_index(0).expect("a child"));
        assert!(card(0).has_css_class(SELECTED_CARD_CLASS));
        assert!(!card(1).has_css_class(SELECTED_CARD_CLASS));
        manager.flow.select_child(&manager.flow.child_at_index(1).expect("a child"));
        assert!(!card(0).has_css_class(SELECTED_CARD_CLASS));
        assert!(card(1).has_css_class(SELECTED_CARD_CLASS));
    }

    /// A card has a menu with Edit, Clone and Delete.
    #[gtk::test]
    fn a_card_has_a_menu_to_edit_clone_and_delete_it() {
        let manager = TemplatesWindow::build(None);
        // Nothing is selected, so each action finds no template and does nothing; an action that
        // does not exist would be an error.
        for name in ["card.edit", "card.clone", "card.delete"] {
            assert!(manager.window.activate_action(name, None).is_ok(), "{name}");
        }
        assert!(manager.window.activate_action("card.missing", None).is_err());
    }

    fn entry(title: &str, description: &str, author: Option<&str>, size: (f64, f64), updated_ms: u64) -> TemplateEntry {
        TemplateEntry {
            path: PathBuf::from(format!("/templates/{title}.akt")),
            summary: Ok(TemplateSummary {
                title: title.to_string(),
                description: description.to_string(),
                author: author.map(str::to_string),
                created_ms: 1,
                updated_ms,
                page_size_points: size,
                thumbnail: None,
            }),
        }
    }

    fn broken(name: &str) -> TemplateEntry {
        TemplateEntry { path: PathBuf::from(format!("/templates/{name}.akt")), summary: Err(String::from("not a template")) }
    }

    fn titles(entries: &[&TemplateEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| match &entry.summary {
                Ok(summary) => summary.title.clone(),
                Err(_) => entry.path.file_stem().unwrap().to_string_lossy().into_owned(),
            })
            .collect()
    }

    #[test]
    fn templates_are_searched_filtered_and_sorted() {
        let letter = (612.0, 792.0);
        let a4 = (595.28, 841.89);
        let entries = vec![
            entry("Alpha", "Company branded", Some("Jane"), letter, 100),
            entry("Beta", "Large format", None, a4, 300),
            entry("Gamma", "", Some("Ravi"), letter, 200),
            broken("zzz"),
        ];
        assert_eq!(titles(&visible_entries(&entries, "", None, false)), ["Alpha", "Beta", "Gamma", "zzz"]);
        assert_eq!(titles(&visible_entries(&entries, "", None, true)), ["Beta", "Gamma", "Alpha", "zzz"]);
        assert_eq!(titles(&visible_entries(&entries, "BRANDED", None, false)), ["Alpha"], "case-insensitive, in the description");
        assert_eq!(titles(&visible_entries(&entries, "ravi", None, false)), ["Gamma"], "in the author");
        assert_eq!(titles(&visible_entries(&entries, "", Some("Letter"), false)), ["Alpha", "Gamma"]);
        assert_eq!(titles(&visible_entries(&entries, "alpha", Some("A4"), false)), Vec::<String>::new());
    }

    #[test]
    fn the_filter_lists_each_page_size_once() {
        let entries = vec![
            entry("A", "", None, (612.0, 792.0), 1),
            entry("B", "", None, (792.0, 612.0), 1),
            entry("C", "", None, (595.28, 841.89), 1),
            broken("x"),
        ];
        assert_eq!(page_sizes(&entries), ["A4", "Letter"]);
    }
}
