//! The Manage Templates window: the user's templates as large thumbnails or as a list, which can be
//! sorted, searched, filtered by page size, edited, copied and deleted.
//!
//! It is a libadwaita window: a header bar with a search button and the menu (view, sort, new
//! template, the templates folder), and the templates below it.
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

use crate::app_settings::TemplateManagerLayout;
use crate::template_storage::{TemplateEntry, TemplateSummary};
use crate::ui::column_layout::{ColumnLayout, ColumnSpec};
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
                let matches_size = size.is_none_or(|wanted| summary.page_size == wanted);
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
        if !sizes.contains(&summary.page_size) {
            sizes.push(summary.page_size.clone());
        }
    }
    sizes.sort();
    sizes
}

thread_local! {
    /// The one Manage Templates window, while it is open.
    static WINDOW: RefCell<Option<Rc<TemplatesWindow>>> = const { RefCell::new(None) };
    /// Whether the stylesheet of the template cards has been added.
    static STYLE_INSTALLED: Cell<bool> = const { Cell::new(false) };
    /// The layout the window opens in, and what to tell when the user changes it.
    static SAVED_LAYOUT: Cell<TemplateManagerLayout> = const { Cell::new(TemplateManagerLayout::Cards) };
    static ON_LAYOUT_CHANGED: RefCell<Option<Rc<dyn Fn(TemplateManagerLayout)>>> = const { RefCell::new(None) };
}

/// Sets the layout the Manage Templates window opens in (the cards when none was saved), and what
/// is told when the user changes it, so it can be saved.
pub(crate) fn install(layout: TemplateManagerLayout, on_change: impl Fn(TemplateManagerLayout) + 'static) {
    SAVED_LAYOUT.with(|saved| saved.set(layout));
    ON_LAYOUT_CHANGED.with(|slot| *slot.borrow_mut() = Some(Rc::new(on_change)));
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
    if let Some(path) = reveal {
        *manager.reveal_next.borrow_mut() = Some(path.to_path_buf());
    }
    manager.reload();
    manager.window.present();
}

/// Shows the templates again, when the window is open: a save in an editor can change the list, and
/// a template that was replaced leaves it without any file changing.
pub(crate) fn refresh() {
    if let Some(manager) = WINDOW.with(|slot| slot.borrow().clone()) {
        manager.reload();
    }
}

/// A spinner over a line of text, for a place whose contents are still being read.
pub(crate) fn waiting_view(text: &str) -> gtk::Box {
    let spinner = adw::Spinner::new();
    spinner.set_size_request(32, 32);
    let label = gtk::Label::new(Some(text));
    label.add_css_class("dim-label");
    let view = gtk::Box::new(gtk::Orientation::Vertical, 12);
    view.set_halign(gtk::Align::Center);
    view.set_valign(gtk::Align::Center);
    view.append(&spinner);
    view.append(&label);
    view
}

/// How far the window is with reading the templates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Reading {
    /// They have not been read yet.
    First,
    /// They are shown. Reading them again leaves them in place until the new ones are there.
    Done,
    /// The last time they could not be read.
    Failed,
}

/// How the templates are laid out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ViewMode {
    /// Large thumbnails.
    Cards,
    /// A table with a row for each template.
    List,
}

/// What the buttons of a card or a row can do with their template.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RowAction {
    Edit,
    Clone,
    Delete,
}

/// Called when a button of a card or a row is pressed, with the path of its template.
type OnRowAction = Rc<dyn Fn(RowAction, &Path)>;

/// The class a card carries while it is the selected one, as on the page set list.
const SELECTED_CARD_CLASS: &str = "page-set-card-selected";

/// How wide the list's columns are kept, in characters: the name is never narrower than twelve
/// while there is room, and never wider than forty however long a name is; the paper size and the
/// date are kept at ten.
const NAME_MIN_CHARS: i32 = 12;
const NAME_MAX_CHARS: i32 = 40;
const OTHER_MIN_CHARS: i32 = 10;
/// The room to spare in a row of the list goes mostly to the name, then to the paper size and
/// the date; the description only gets what is left when those are as wide as their contents.
const NAME_WEIGHT: f64 = 0.6;
const OTHER_WEIGHT: f64 = 0.2;
/// The space between the columns of the list.
const COLUMN_SPACING: i32 = 12;

/// Adds what the cards need beyond the application's stylesheet: their buttons show on the
/// selected card, and on another while the pointer is over it.
fn install_style() {
    if STYLE_INSTALLED.with(Cell::get) {
        return;
    }
    let Some(display) = gdk::Display::default() else { return };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        "
        box.template-card-actions {
            opacity: 0;
        }
        box.page-set-card:hover box.template-card-actions,
        box.page-set-card.page-set-card-selected box.template-card-actions {
            opacity: 1;
        }
        ",
    );
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    STYLE_INSTALLED.with(|installed| installed.set(true));
}

struct TemplatesWindow {
    window: adw::Window,
    folder: PathBuf,
    search_button: gtk::ToggleButton,
    new_button: gtk::Button,
    search_bar: gtk::SearchBar,
    search: gtk::SearchEntry,
    size_filter: gtk::DropDown,
    size_model: gtk::StringList,
    menu_button: gtk::MenuButton,
    view_mode: Cell<ViewMode>,
    newest_first: Cell<bool>,
    flow: gtk::FlowBox,
    list: gtk::ListBox,
    /// How wide each column of the list is, for its header and its rows alike.
    list_specs: Rc<RefCell<Vec<ColumnSpec>>>,
    list_header: gtk::Box,
    stack: gtk::Stack,
    empty: adw::StatusPage,
    status: gtk::Label,
    /// The buttons that used to be in the toolbar. They are not shown for now, but keep their
    /// handlers for the place they come back to.
    delete_button: gtk::Button,
    edit_button: gtk::Button,
    entries: RefCell<Vec<TemplateEntry>>,
    /// The paths of the templates shown, in the order of the cards and of the rows.
    shown: RefCell<Vec<PathBuf>>,
    /// While the size filter is being rebuilt, its changes are not filters.
    rebuilding_sizes: Cell<bool>,
    /// While one view mirrors the selection of the other, its changes are not the user's.
    syncing_selection: Cell<bool>,
    reload_pending: Cell<bool>,
    reading: Cell<Reading>,
    /// Set while the templates are being read, and when they have to be read once more after that.
    loading: Cell<bool>,
    load_again: Cell<bool>,
    /// The template to select when the templates have been read.
    reveal_next: RefCell<Option<PathBuf>>,
    /// Set while a copy of a template is being made.
    cloning: Cell<bool>,
    monitor: RefCell<Option<gio::FileMonitor>>,
}

/// A template's thumbnail as a cairo surface, to be drawn scaled into a card.
pub(crate) fn thumbnail_surface(summary: &TemplateSummary) -> Option<gtk::cairo::ImageSurface> {
    surface_of(summary.thumbnail.as_ref()?)
}

/// A thumbnail picture as a cairo surface.
fn surface_of(thumbnail: &crate::state::template::TemplateThumbnailV1) -> Option<gtk::cairo::ImageSurface> {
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
    thumbnail_area_with_picture(surface, width_px).0
}

/// Like [`thumbnail_area`], and the place the picture is kept, so it can be replaced.
fn thumbnail_area_with_picture(
    surface: Option<gtk::cairo::ImageSurface>,
    width_px: i32,
) -> (gtk::DrawingArea, Rc<RefCell<Option<gtk::cairo::ImageSurface>>>) {
    let picture = Rc::new(RefCell::new(surface));
    let area = gtk::DrawingArea::new();
    area.set_content_width(width_px);
    area.set_content_height((f64::from(width_px) * 1.3) as i32);
    area.set_halign(gtk::Align::Center);
    let shown = picture.clone();
    area.set_draw_func(move |_, cr, width, height| {
        let (width, height) = (f64::from(width), f64::from(height));
        let shown = shown.borrow();
        let Some(surface) = shown.as_ref() else {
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
    (area, picture)
}

/// Shows the small picture of the catalog at once, then replaces it with the larger one in the
/// template's file once that has been read, without holding up the window.
fn thumbnail_area_upgrading(summary: &TemplateSummary, path: &Path, width_px: i32) -> gtk::DrawingArea {
    let (area, picture) = thumbnail_area_with_picture(thumbnail_surface(summary), width_px);
    let (shown, path) = (area.clone(), path.to_path_buf());
    glib::spawn_future_local(async move {
        let large = relm4::spawn_blocking(move || crate::template_catalog::read_large_thumbnail(&path)).await;
        if let Some(surface) = large.ok().flatten().as_ref().and_then(surface_of) {
            *picture.borrow_mut() = Some(surface);
            shown.queue_draw();
        }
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

/// A button of a card or a row. The buttons act on the template they belong to, whichever is selected.
fn action_button(
    action: RowAction,
    label: Option<&str>,
    icon: &str,
    tooltip: &str,
    path: &Path,
    on_action: &OnRowAction,
) -> gtk::Button {
    let button = match label {
        Some(label) => gtk::Button::with_label(label),
        None => gtk::Button::from_icon_name(icon),
    };
    button.set_tooltip_text(Some(tooltip));
    button.set_valign(gtk::Align::Center);
    let (path, on_action) = (path.to_path_buf(), on_action.clone());
    button.connect_clicked(move |_| on_action(action, &path));
    button
}

/// The buttons over the bottom right of a card's thumbnail: Edit and Clone with their names, and
/// Delete as an icon in the danger style. They show on the selected card, and on another while the
/// pointer is on it.
fn card_buttons(entry: &TemplateEntry, on_action: &OnRowAction) -> gtk::Box {
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    actions.add_css_class("template-card-actions");
    actions.set_halign(gtk::Align::End);
    actions.set_valign(gtk::Align::End);
    actions.set_margin_bottom(8);
    actions.set_margin_end(8);
    actions.set_margin_start(8);
    if entry.summary.is_ok() {
        actions.append(&action_button(RowAction::Edit, Some("Edit"), "", "Edit this template", &entry.path, on_action));
        actions.append(&action_button(RowAction::Clone, Some("Clone"), "", "Make a copy of this template", &entry.path, on_action));
    }
    let delete = action_button(RowAction::Delete, None, "user-trash-symbolic", "Delete this template", &entry.path, on_action);
    delete.add_css_class("destructive-action");
    actions.append(&delete);
    actions
}

/// One card: the thumbnail with its buttons inside it, then the title, the description and a line
/// of details.
fn build_card(entry: &TemplateEntry, on_action: &OnRowAction) -> gtk::Box {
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

    // The rounded rectangle that holds the thumbnail; the buttons sit on its bottom right.
    let frame = gtk::Frame::new(None);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&frame));
    overlay.add_overlay(&card_buttons(entry, on_action));
    card.append(&overlay);

    match &entry.summary {
        Ok(summary) => {
            frame.set_child(Some(&thumbnail_area_upgrading(summary, &entry.path, THUMBNAIL_WIDTH_PX)));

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
            card.append(&dim_label(&paper_text(summary, true), "caption"));
            if let Some(author) = summary.author.as_deref().filter(|author| !author.is_empty()) {
                card.append(&dim_label(&format!("By {author}"), "caption"));
            }
            outer.set_tooltip_text(Some(&entry.path.display().to_string()));
        }
        Err(message) => {
            // A file that cannot be read has a warning where the thumbnail would be.
            let icon = gtk::Image::from_icon_name("dialog-warning-symbolic");
            icon.set_pixel_size(48);
            icon.set_halign(gtk::Align::Center);
            icon.set_valign(gtk::Align::Center);
            frame.set_child(Some(&icon));
            frame.set_size_request(THUMBNAIL_WIDTH_PX, (f64::from(THUMBNAIL_WIDTH_PX) * 1.3) as i32);
            let name = entry.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let title = gtk::Label::new(Some(&name));
            title.add_css_class("heading");
            title.set_xalign(0.0);
            title.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            card.append(&title);
            let reason = dim_label(message, "caption");
            reason.set_lines(4);
            reason.set_max_width_chars(28);
            card.append(&reason);
            outer.set_tooltip_text(Some(message));
        }
    }
    outer
}

/// The paper size of a template as one line: "Letter, portrait", and with `with_date` the day it
/// was last updated.
fn paper_text(summary: &TemplateSummary, with_date: bool) -> String {
    let mut text = summary.paper_line();
    if with_date {
        let updated = date_text(summary.updated_ms);
        if !updated.is_empty() {
            text.push_str(&format!(" \u{b7} Updated {updated}"));
        }
    }
    text
}

/// A cell of the list: a label that is cut with an ellipsis when its column is too narrow.
fn list_cell(text: &str, css: &[&str]) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    for class in css {
        label.add_css_class(class);
    }
    label
}

/// The line of column titles above the list.
fn list_header(specs: &Rc<RefCell<Vec<ColumnSpec>>>) -> gtk::Box {
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    header.set_layout_manager(Some(ColumnLayout::new(specs.clone(), COLUMN_SPACING)));
    header.set_margin_top(8);
    header.set_margin_bottom(8);
    // The same side margins as a row, so the titles sit over their columns.
    header.set_margin_start(12);
    header.set_margin_end(12);
    for (title, align) in [("Template", 0.0), ("Description", 0.0), ("Paper size", 0.0), ("Last updated", 0.0), ("Actions", 1.0)] {
        let label = list_cell(title, &["dim-label", "heading"]);
        label.set_xalign(align);
        header.append(&label);
    }
    header
}

/// One row of the list: name, description, paper size, date, and icon buttons.
fn build_list_row(entry: &TemplateEntry, specs: &Rc<RefCell<Vec<ColumnSpec>>>, on_action: &OnRowAction) -> gtk::ListBoxRow {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    content.set_layout_manager(Some(ColumnLayout::new(specs.clone(), COLUMN_SPACING)));
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let (name, description, size, updated) = match &entry.summary {
        Ok(summary) => (
            summary.title.clone(),
            summary.description.replace('\n', " "),
            paper_text(summary, false),
            date_text(summary.updated_ms),
        ),
        Err(message) => (
            entry.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            message.clone(),
            String::new(),
            String::new(),
        ),
    };
    content.append(&list_cell(&name, &["heading"]));
    content.append(&list_cell(&description, &["dim-label"]));
    content.append(&list_cell(&size, &["dim-label"]));
    content.append(&list_cell(&updated, &["dim-label"]));

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    actions.add_css_class("template-row-actions");
    actions.set_halign(gtk::Align::End);
    if entry.summary.is_ok() {
        let edit = action_button(RowAction::Edit, None, "document-edit-symbolic", "Edit this template", &entry.path, on_action);
        let clone = action_button(RowAction::Clone, None, "edit-copy-symbolic", "Make a copy of this template", &entry.path, on_action);
        for button in [&edit, &clone] {
            button.add_css_class("flat");
        }
        actions.append(&edit);
        actions.append(&clone);
    }
    let delete = action_button(RowAction::Delete, None, "user-trash-symbolic", "Delete this template", &entry.path, on_action);
    delete.add_css_class("flat");
    delete.add_css_class("error");
    actions.append(&delete);
    content.append(&actions);

    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&content));
    row.set_tooltip_text(Some(&entry.path.display().to_string()));
    row
}

impl TemplatesWindow {
    fn build(parent: Option<&gtk::Window>) -> Rc<Self> {
        install_style();
        let folder = crate::template_catalog::current()
            .map(|catalog| catalog.directory().to_path_buf())
            .unwrap_or_else(|_| PathBuf::from("templates"));
        // The folder may not exist yet, and a folder that is not there cannot be watched.
        let _ = std::fs::create_dir_all(&folder);
        let window = adw::Window::new();
        window.set_title(Some("Manage Templates"));
        window.set_default_size(1000, 720);
        // Not transient: GNOME keeps a transient window above its parent, and this one is meant to
        // be moved around freely beside the main window.
        let _ = parent;

        // The header bar: the search toggle, the title, and the menu.
        let search_button = gtk::ToggleButton::new();
        search_button.set_icon_name("system-search-symbolic");
        search_button.set_tooltip_text(Some("Search templates (Ctrl+F)"));
        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        menu_button.set_primary(true);
        menu_button.set_tooltip_text(Some("Main menu"));
        let new_button = gtk::Button::with_label("New Template");
        new_button.set_tooltip_text(Some("Create a template from a blank page or a standard template"));
        new_button.set_action_name(Some("manager.new"));
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new("Manage Templates", "")));
        header.pack_start(&search_button);
        // Packed after the menu button, so it sits to the left of it.
        header.pack_end(&menu_button);
        header.pack_end(&new_button);

        // The search bar below it: the search, and the page size to show.
        let search = gtk::SearchEntry::new();
        search.set_placeholder_text(Some("Search templates"));
        search.set_hexpand(true);
        let size_model = gtk::StringList::new(&[ALL_SIZES]);
        let size_filter = gtk::DropDown::new(Some(size_model.clone()), gtk::Expression::NONE);
        size_filter.set_tooltip_text(Some("Show one page size"));
        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        search_row.set_margin_top(4);
        search_row.set_margin_bottom(4);
        search_row.append(&search);
        search_row.append(&size_filter);
        let search_bar = gtk::SearchBar::new();
        search_bar.set_child(Some(&search_row));
        search_bar.connect_entry(&search);
        search_bar.set_key_capture_widget(Some(&window));
        search_button
            .bind_property("active", &search_bar, "search-mode-enabled")
            .bidirectional()
            .sync_create()
            .build();

        // The buttons that were in the toolbar before. They are not shown for now.
        let edit_button = gtk::Button::with_label("Edit");
        edit_button.set_tooltip_text(Some("Open the selected template in an editor window"));
        edit_button.set_sensitive(false);
        let delete_button = gtk::Button::with_label("Delete");
        delete_button.add_css_class("destructive-action");
        delete_button.set_sensitive(false);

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
        let cards_scroller = gtk::ScrolledWindow::new();
        cards_scroller.set_child(Some(&flow));
        cards_scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        cards_scroller.set_vexpand(true);

        let list_specs: Rc<RefCell<Vec<ColumnSpec>>> = Rc::new(RefCell::new(Vec::new()));
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.set_activate_on_single_click(false);
        let list_scroller = gtk::ScrolledWindow::new();
        list_scroller.set_child(Some(&list));
        list_scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        list_scroller.set_vexpand(true);
        let list_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let list_header = list_header(&list_specs);
        // The titles sit in a row of a list of their own, so they have the padding the rows have
        // and every column lines up.
        let header_row = gtk::ListBoxRow::new();
        header_row.set_activatable(false);
        header_row.set_selectable(false);
        header_row.set_child(Some(&list_header));
        let header_list = gtk::ListBox::new();
        header_list.set_selection_mode(gtk::SelectionMode::None);
        header_list.append(&header_row);
        list_page.append(&header_list);
        list_page.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        list_page.append(&list_scroller);

        // Shown instead of the templates when there are none, or none match the search.
        let empty = adw::StatusPage::new();
        empty.set_vexpand(true);

        let stack = gtk::Stack::new();
        stack.add_named(&cards_scroller, Some("cards"));
        stack.add_named(&list_page, Some("list"));
        stack.add_named(&empty, Some("empty"));
        stack.add_named(&waiting_view("Reading the templates\u{2026}"), Some("loading"));
        let failed = adw::StatusPage::new();
        failed.set_icon_name(Some("dialog-warning-symbolic"));
        failed.set_title("The templates could not be read");
        failed.set_description(Some("The application database did not answer as expected. Your templates have not been changed."));
        let retry = gtk::Button::with_label("Try Again");
        retry.add_css_class("pill");
        retry.set_halign(gtk::Align::Center);
        retry.set_action_name(Some("manager.reload"));
        failed.set_child(Some(&retry));
        stack.add_named(&failed, Some("failed"));
        stack.set_vexpand(true);

        let status = gtk::Label::new(None);
        status.add_css_class("dim-label");
        status.set_xalign(0.0);
        status.set_margin_start(12);
        status.set_margin_top(6);
        status.set_margin_bottom(6);

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.add_top_bar(&search_bar);
        toolbar.set_content(Some(&stack));
        toolbar.add_bottom_bar(&status);
        window.set_content(Some(&toolbar));
        // The window starts with the focus on the search button. On the grid of cards it would
        // select the first card, as though the user had.
        GtkWindowExt::set_focus(&window, Some(&search_button));

        let manager = Rc::new(Self {
            window: window.clone(),
            folder,
            search_button,
            new_button,
            search_bar,
            search,
            size_filter,
            size_model,
            menu_button,
            view_mode: Cell::new(match SAVED_LAYOUT.with(Cell::get) {
                TemplateManagerLayout::Cards => ViewMode::Cards,
                TemplateManagerLayout::List => ViewMode::List,
            }),
            newest_first: Cell::new(false),
            flow,
            list,
            list_specs,
            list_header,
            stack,
            empty,
            status,
            delete_button,
            edit_button,
            entries: RefCell::new(Vec::new()),
            shown: RefCell::new(Vec::new()),
            rebuilding_sizes: Cell::new(false),
            syncing_selection: Cell::new(false),
            reload_pending: Cell::new(false),
            reading: Cell::new(Reading::Done),
            loading: Cell::new(false),
            load_again: Cell::new(false),
            reveal_next: RefCell::new(None),
            cloning: Cell::new(false),
            monitor: RefCell::new(None),
        });
        manager.wire();
        manager.watch_folder();
        manager
    }

    /// The window as a plain GTK window, for what takes one.
    fn parent(&self) -> &gtk::Window {
        self.window.upcast_ref()
    }

    /// What a button of a card or a row does: select its template, then act on it.
    fn row_action(self: &Rc<Self>) -> OnRowAction {
        let weak = Rc::downgrade(self);
        Rc::new(move |action, path| {
            let Some(manager) = weak.upgrade() else { return };
            manager.select_path(path);
            match action {
                RowAction::Edit => manager.edit_selected(),
                RowAction::Clone => manager.clone_selected(),
                RowAction::Delete => manager.confirm_delete(),
            }
        })
    }

    /// The menu of the header bar: how the templates are laid out and sorted, a new template, and
    /// the templates folder.
    fn menu_model() -> gio::Menu {
        let menu = gio::Menu::new();
        let view = gio::Menu::new();
        view.append(Some("Cards"), Some("manager.view::cards"));
        view.append(Some("List"), Some("manager.view::list"));
        menu.append_section(Some("View"), &view);
        let sort = gio::Menu::new();
        sort.append(Some("Name"), Some("manager.sort::name"));
        sort.append(Some("Last Updated"), Some("manager.sort::updated"));
        menu.append_section(Some("Sort"), &sort);
        let other = gio::Menu::new();
        other.append(Some("Show Template Folder"), Some("manager.folder"));
        menu.append_section(None, &other);
        menu
    }

    /// The actions of the header bar's menu.
    fn install_menu_actions(self: &Rc<Self>) {
        let group = gio::SimpleActionGroup::new();
        let radio = |name: &str, initial: &str, apply: fn(&Rc<TemplatesWindow>, &str)| {
            let action = gio::SimpleAction::new_stateful(name, Some(glib::VariantTy::STRING), &initial.to_variant());
            let weak = Rc::downgrade(self);
            action.connect_activate(move |action, parameter| {
                let (Some(manager), Some(parameter)) = (weak.upgrade(), parameter) else { return };
                let Some(choice) = parameter.str() else { return };
                action.set_state(parameter);
                apply(&manager, choice);
            });
            group.add_action(&action);
        };
        let initial = match self.view_mode.get() {
            ViewMode::Cards => "cards",
            ViewMode::List => "list",
        };
        radio("view", initial, |manager, choice| {
            manager.set_view_mode(if choice == "list" { ViewMode::List } else { ViewMode::Cards });
        });
        radio("sort", "name", |manager, choice| {
            manager.newest_first.set(choice == "updated");
            manager.rebuild_cards();
        });
        let simple = |name: &str, run: fn(&Rc<TemplatesWindow>)| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(manager) = weak.upgrade() {
                    run(&manager);
                }
            });
            group.add_action(&action);
        };
        simple("reload", |manager| manager.reload());
        simple("new", |manager| {
            crate::ui::template_editor_window::open(
                Some(manager.parent()),
                crate::ui::template_editor_window::TemplateSource::New,
            );
        });
        simple("folder", |manager| {
            let _ = std::fs::create_dir_all(&manager.folder);
            if let Err(error) = crate::platform::open_path(&manager.folder) {
                crate::ui::blueprint::error_dialog::AkhErrorDialog::new(&format!("Unable to open the templates folder: {error}"))
                    .with_title("Templates")
                    .with_subtitle("The templates folder could not be opened")
                    .with_button_label("Close")
                    .show_modal(manager.parent());
            }
        });
        self.window.insert_action_group("manager", Some(&group));
        self.menu_button.set_menu_model(Some(&Self::menu_model()));
    }

    fn wire(self: &Rc<Self>) {
        self.install_menu_actions();
        {
            let weak = Rc::downgrade(self);
            self.search.connect_search_changed(move |_| {
                if let Some(manager) = weak.upgrade() {
                    manager.rebuild_cards();
                }
            });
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
            // Closing the search leaves nothing filtered that cannot be seen.
            let weak = Rc::downgrade(self);
            self.search_bar.connect_search_mode_enabled_notify(move |bar| {
                if bar.is_search_mode() {
                    return;
                }
                if let Some(manager) = weak.upgrade() {
                    manager.search.set_text("");
                    manager.size_filter.set_selected(0);
                    manager.rebuild_cards();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.flow.connect_selected_children_changed(move |_| {
                if let Some(manager) = weak.upgrade() {
                    manager.mirror_selection(ViewMode::Cards);
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.list.connect_row_selected(move |_, _| {
                if let Some(manager) = weak.upgrade() {
                    manager.mirror_selection(ViewMode::List);
                }
            });
        }
        {
            // Double-clicking a card or a row, or pressing Enter on it, opens it.
            let weak = Rc::downgrade(self);
            self.flow.connect_child_activated(move |_, _| {
                if let Some(manager) = weak.upgrade() {
                    manager.edit_selected();
                }
            });
            let weak = Rc::downgrade(self);
            self.list.connect_row_activated(move |_, _| {
                if let Some(manager) = weak.upgrade() {
                    manager.edit_selected();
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
            let weak = Rc::downgrade(self);
            self.delete_button.connect_clicked(move |_| {
                if let Some(manager) = weak.upgrade() {
                    manager.confirm_delete();
                }
            });
        }
        {
            // Escape closes the window. Ctrl+F opens the search, and Ctrl+, the preferences of the
            // application, as in its other windows.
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

            let shortcuts = gtk::ShortcutController::new();
            shortcuts.set_scope(gtk::ShortcutScope::Local);
            let weak = Rc::downgrade(self);
            shortcuts.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string("<Control>f"),
                Some(gtk::CallbackAction::new(move |_, _| {
                    if let Some(manager) = weak.upgrade() {
                        manager.search_button.set_active(true);
                        manager.search.grab_focus();
                    }
                    glib::Propagation::Stop
                })),
            ));
            shortcuts.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string("<Control>comma"),
                Some(gtk::CallbackAction::new(|_, _| {
                    let _ = relm4::main_application().activate_action("accel-preferences", None);
                    glib::Propagation::Stop
                })),
            ));
            self.window.add_controller(shortcuts);
        }
        // Right-clicking a card or a row selects it and offers what can be done with it.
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

            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_SECONDARY);
            {
                let weak = Rc::downgrade(self);
                click.connect_pressed(move |_, _, x, y| {
                    let Some(manager) = weak.upgrade() else { return };
                    let Some(child) = manager.flow.child_at_pos(x as i32, y as i32) else { return };
                    manager.flow.select_child(&child);
                    manager.popup_card_menu(manager.flow.upcast_ref(), x, y);
                });
            }
            self.flow.add_controller(click);
            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_SECONDARY);
            {
                let weak = Rc::downgrade(self);
                click.connect_pressed(move |_, _, x, y| {
                    let Some(manager) = weak.upgrade() else { return };
                    let Some(row) = manager.list.row_at_y(y as i32) else { return };
                    manager.list.select_row(Some(&row));
                    manager.popup_card_menu(manager.list.upcast_ref(), x, y);
                });
            }
            self.list.add_controller(click);
        }
        // Closing the window lets the next open build a fresh one.
        self.window.connect_close_request(|_| {
            WINDOW.with(|slot| slot.borrow_mut().take());
            glib::Propagation::Proceed
        });
    }

    /// Opens the menu of a card or a row at a point of `source`.
    fn popup_card_menu(&self, source: &gtk::Widget, x: f64, y: f64) {
        let menu = gio::Menu::new();
        menu.append(Some("Edit"), Some("card.edit"));
        menu.append(Some("Clone"), Some("card.clone"));
        menu.append(Some("Delete"), Some("card.delete"));
        // The menu is attached to the window and goes when it is closed. It must not be a child of
        // the grid or of a card: choosing Clone or Delete rebuilds the cards while the menu is
        // still closing.
        let popover = gtk::PopoverMenu::from_model(Some(&menu));
        popover.set_parent(&self.window);
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);
        let (local_x, local_y) = source.translate_coordinates(&self.window, x, y).unwrap_or((x, y));
        popover.set_pointing_to(Some(&gdk::Rectangle::new(local_x as i32, local_y as i32, 1, 1)));
        popover.connect_closed(|popover| {
            let popover = popover.clone();
            glib::idle_add_local_once(move || popover.unparent());
        });
        popover.popup();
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
        if self.cloning.replace(true) {
            return;
        }
        let manager = self.clone();
        glib::spawn_future_local(async move {
            let cloned = crate::template_catalog::in_background(move |catalog| {
                let id = catalog.id_of(&path)?;
                catalog.clone_template(&id)
            })
            .await;
            manager.cloning.set(false);
            match cloned {
                Ok(copy) => {
                    *manager.reveal_next.borrow_mut() = Some(copy.path);
                    manager.reload();
                }
                Err(message) => crate::ui::template_editor_window::show_message(
                    Some(manager.parent()),
                    "The template could not be cloned",
                    &message,
                ),
            }
        });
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

    /// The selection of one view changed: the other shows the same one, and the buttons follow.
    fn mirror_selection(&self, from: ViewMode) {
        if self.syncing_selection.get() {
            return;
        }
        self.syncing_selection.set(true);
        let index = match from {
            ViewMode::Cards => self.flow.selected_children().first().map(|child| child.index()),
            ViewMode::List => self.list.selected_row().map(|row| row.index()),
        };
        match from {
            ViewMode::Cards => match index.and_then(|index| self.list.row_at_index(index)) {
                Some(row) => self.list.select_row(Some(&row)),
                None => self.list.unselect_all(),
            },
            ViewMode::List => match index.and_then(|index| self.flow.child_at_index(index)) {
                Some(child) => self.flow.select_child(&child),
                None => self.flow.unselect_all(),
            },
        }
        self.syncing_selection.set(false);
        let selected = index.is_some();
        self.delete_button.set_sensitive(selected);
        self.edit_button.set_sensitive(selected);
        self.show_selection();
    }

    /// Opens the selected template in an editor window.
    fn edit_selected(&self) {
        if let Some(path) = self.selected_path() {
            crate::ui::template_editor_window::open(
                Some(self.parent()),
                crate::ui::template_editor_window::TemplateSource::Existing(path),
            );
        }
    }

    fn selected_size(&self) -> Option<String> {
        let index = self.size_filter.selected();
        (index > 0).then(|| self.size_model.string(index).map(|text| text.to_string())).flatten()
    }

    /// Shows the page for the view that is chosen, or the message when there is nothing to show.
    fn show_page(&self) {
        let name = if self.reading.get() == Reading::First {
            "loading"
        } else if self.reading.get() == Reading::Failed {
            "failed"
        } else if self.shown.borrow().is_empty() {
            "empty"
        } else {
            match self.view_mode.get() {
                ViewMode::Cards => "cards",
                ViewMode::List => "list",
            }
        };
        self.stack.set_visible_child_name(name);
    }

    /// Switches the layout, and tells the application so it can be remembered.
    fn set_view_mode(&self, mode: ViewMode) {
        self.view_mode.set(mode);
        self.show_page();
        let layout = match mode {
            ViewMode::Cards => TemplateManagerLayout::Cards,
            ViewMode::List => TemplateManagerLayout::List,
        };
        let callback = ON_LAYOUT_CHANGED.with(|slot| slot.borrow().clone());
        if let Some(callback) = callback {
            callback(layout);
        }
    }

    /// Reads the templates again, and shows them when they are there. A call while they are being
    /// read makes sure they are read once more, as what is being read may be out of date by then.
    fn reload(self: &Rc<Self>) {
        if self.loading.replace(true) {
            self.load_again.set(true);
            return;
        }
        if self.entries.borrow().is_empty() {
            self.reading.set(Reading::First);
            self.show_page();
            self.status.set_text("");
        }
        let manager = self.clone();
        glib::spawn_future_local(async move {
            let entries = loop {
                manager.load_again.set(false);
                let entries = crate::template_catalog::in_background(|catalog| catalog.list()).await;
                if !manager.load_again.get() {
                    break entries;
                }
            };
            manager.loading.set(false);
            manager.show_entries(entries);
        });
    }

    /// Shows the templates that were read, or that they could not be.
    fn show_entries(self: &Rc<Self>, entries: Result<Vec<TemplateEntry>, String>) {
        let selected = self.selected_path();
        self.reading.set(if entries.is_ok() { Reading::Done } else { Reading::Failed });
        *self.entries.borrow_mut() = entries.unwrap_or_default();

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
        if self.reading.get() == Reading::Failed {
            self.status.set_text("");
            return;
        }
        let reveal = self.reveal_next.borrow_mut().take();
        if let Some(path) = reveal {
            self.reveal(&path);
        } else if let Some(path) = selected {
            self.select_path(&path);
        }
    }

    /// Fills the cards and the rows from the templates, by the search, the size filter and the sort
    /// order, and shows the message instead when there are none to show.
    fn rebuild_cards(self: &Rc<Self>) {
        self.syncing_selection.set(true);
        while let Some(child) = self.flow.first_child() {
            self.flow.remove(&child);
        }
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let on_action = self.row_action();
        let entries = self.entries.borrow();
        let size = self.selected_size();
        let search = self.search.text();
        let visible = visible_entries(&entries, search.as_str(), size.as_deref(), self.newest_first.get());

        let mut shown = Vec::new();
        for entry in &visible {
            self.flow.append(&build_card(entry, &on_action));
            self.list.append(&build_list_row(entry, &self.list_specs, &on_action));
            shown.push(entry.path.clone());
        }
        *self.shown.borrow_mut() = shown;
        self.syncing_selection.set(false);
        self.update_list_columns();

        let total = entries.len();
        if total == 0 {
            self.empty.set_icon_name(Some("document-new-symbolic"));
            self.empty.set_title("No templates yet");
            self.empty.set_description(Some(
                "Choose New Template from the menu, or use \u{201c}Save As Template\u{201d} on a page set.",
            ));
        } else if visible.is_empty() {
            self.empty.set_icon_name(Some("edit-find-symbolic"));
            self.empty.set_title("No templates match");
            self.empty.set_description(None);
        }
        self.show_page();
        self.status.set_text(&if total == visible.len() {
            format!("{total} {}", if total == 1 { "template" } else { "templates" })
        } else {
            format!("{} of {total} templates", visible.len())
        });
        self.delete_button.set_sensitive(false);
        self.edit_button.set_sensitive(false);
    }

    /// Works out the width each column of the list wants from what is in it, and tells the header
    /// and the rows.
    ///
    /// A column is never wider than its widest cell. The actions column is exactly as wide as its
    /// buttons; the description has no limit, and only takes what the others leave.
    fn update_list_columns(&self) {
        let natural = |widget: &gtk::Widget| widget.measure(gtk::Orientation::Horizontal, -1).1;
        // The widest cell of each column, from the header and every row.
        let mut widest = [0i32; 5];
        let mut take = |cells: &gtk::Widget| {
            let mut child = cells.first_child();
            let mut column = 0;
            while let Some(cell) = child {
                if column < widest.len() {
                    widest[column] = widest[column].max(natural(&cell));
                }
                column += 1;
                child = cell.next_sibling();
            }
        };
        take(self.list_header.upcast_ref());
        let mut index = 0;
        while let Some(row) = self.list.row_at_index(index) {
            if let Some(content) = row.child() {
                take(&content);
            }
            index += 1;
        }
        let context = self.list.pango_context();
        let metrics = context.metrics(None, None);
        let character = (metrics.approximate_char_width() / gtk::pango::SCALE).max(1);
        let others = |index: usize| {
            let wide = widest[index];
            ColumnSpec { min: (OTHER_MIN_CHARS * character).min(wide), max: Some(wide), weight: OTHER_WEIGHT, shrink_rank: 1 }
        };
        let name_max = widest[0].min(NAME_MAX_CHARS * character);
        *self.list_specs.borrow_mut() = vec![
            ColumnSpec { min: (NAME_MIN_CHARS * character).min(name_max), max: Some(name_max), weight: NAME_WEIGHT, shrink_rank: 2 },
            ColumnSpec { min: 0, max: None, weight: 0.0, shrink_rank: 0 },
            others(2),
            others(3),
            ColumnSpec::fixed(widest[4]),
        ];
        self.list_header.queue_resize();
        let mut index = 0;
        while let Some(row) = self.list.row_at_index(index) {
            if let Some(content) = row.child() {
                content.queue_resize();
            }
            index += 1;
        }
    }

    fn selected_index(&self) -> Option<usize> {
        let index = match self.view_mode.get() {
            ViewMode::Cards => self.flow.selected_children().first().map(|child| child.index()),
            ViewMode::List => self.list.selected_row().map(|row| row.index()),
        };
        usize::try_from(index?).ok()
    }

    fn selected_path(&self) -> Option<PathBuf> {
        self.shown.borrow().get(self.selected_index()?).cloned()
    }

    fn select_path(&self, path: &Path) {
        let position = self.shown.borrow().iter().position(|shown| shown == path);
        let Some(index) = position.and_then(|index| i32::try_from(index).ok()) else { return };
        self.syncing_selection.set(true);
        if let Some(child) = self.flow.child_at_index(index) {
            self.flow.select_child(&child);
        }
        if let Some(row) = self.list.row_at_index(index) {
            self.list.select_row(Some(&row));
        }
        self.syncing_selection.set(false);
        self.mirror_selection(self.view_mode.get());
        match self.view_mode.get() {
            ViewMode::Cards => {
                if let Some(child) = self.flow.child_at_index(index) {
                    child.grab_focus();
                }
            }
            ViewMode::List => {
                if let Some(row) = self.list.row_at_index(index) {
                    row.grab_focus();
                }
            }
        }
    }

    /// Selects a template and scrolls to it, clearing a search or filter that hides it.
    fn reveal(self: &Rc<Self>, path: &Path) {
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
                let (weak, path) = (weak.clone(), path.clone());
                glib::spawn_future_local(async move {
                    let deleted =
                        crate::template_catalog::in_background(move |catalog| catalog.delete(&catalog.id_of(&path)?)).await;
                    let Some(manager) = weak.upgrade() else { return };
                    if let Err(message) = deleted {
                        crate::ui::template_editor_window::show_message(
                            Some(manager.parent()),
                            "The template could not be deleted",
                            &message,
                        );
                    }
                    manager.reload();
                });
            },
        );
        dialog.alert.set_body("The template will be removed from your templates. Reports made from it will not be changed.");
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

    /// The widths of the cells of a row of the list, from the name to the actions.
    fn cell_widths(row: &gtk::Widget) -> Vec<i32> {
        let mut widths = Vec::new();
        let mut child = row.first_child();
        while let Some(cell) = child {
            widths.push(cell.width());
            child = cell.next_sibling();
        }
        widths
    }

    fn settle(manager: &TemplatesWindow, width: i32) {
        // A window that is showing is not resized everywhere, so the size is set while it is hidden.
        manager.window.set_visible(false);
        manager.window.set_default_size(width, 500);
        manager.window.present();
        for _ in 0..30 {
            while glib::MainContext::default().iteration(false) {}
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The header and every row give each column the same width, and the room goes to the name
    /// before the paper size and the date, and to the description last.
    #[gtk::test]
    fn the_list_columns_line_up_and_share_the_room_by_priority() {
        let manager = manager_with(vec![
            entry("Alpha", "A fairly long description of the first template", None, (612.0, 792.0), 1),
            entry("Beta", "Second", None, (595.0, 842.0), 2),
        ]);
        manager.window.activate_action("manager.view", Some(&"list".to_variant())).expect("the action");

        // Wide: every column is as wide as its widest cell, and the description takes the rest.
        settle(&manager, 1800);
        let header = cell_widths(manager.list_header.upcast_ref());
        let first = cell_widths(&manager.list.row_at_index(0).and_then(|row| row.child()).expect("a row"));
        let second = cell_widths(&manager.list.row_at_index(1).and_then(|row| row.child()).expect("a row"));
        assert_eq!(header, first, "the header and a row line up");
        assert_eq!(first, second, "and so do two rows");
        let specs = manager.list_specs.borrow().clone();
        for index in [0, 2, 3, 4] {
            assert_eq!(Some(first[index]), specs[index].max, "column {index} is as wide as its widest cell");
        }
        assert!(first[1] > 200, "the description took the room that was left: {first:?}");

        // Narrow: the description has given way first, and the actions keep their width.
        settle(&manager, 480);
        let narrow = cell_widths(manager.list_header.upcast_ref());
        let actions = specs[4].max.expect("the actions are fixed");
        assert_eq!(narrow[4], actions, "the actions keep the width their buttons need");
        // How much is left for the description depends on the fonts, but while any other column is
        // short of its widest cell there is nothing left for it.
        let others_are_full = [0, 2, 3].iter().all(|&index| Some(narrow[index]) == specs[index].max);
        assert!(narrow[1] < first[1] && (narrow[1] == 0 || others_are_full), "the description gave way first: {narrow:?}");
        assert!(narrow[0] >= specs[0].min, "the name kept its minimum: {narrow:?}");
        manager.window.close();
    }

    /// The window opens in the layout that was saved, and tells when the user changes it.
    #[gtk::test]
    fn the_window_opens_in_the_saved_layout_and_reports_a_change_of_it() {
        let told = Rc::new(RefCell::new(Vec::new()));
        {
            let told = told.clone();
            install(TemplateManagerLayout::List, move |layout| told.borrow_mut().push(layout));
        }
        let manager = manager_with(two());
        assert_eq!(manager.view_mode.get(), ViewMode::List);
        assert_eq!(manager.stack.visible_child_name().as_deref(), Some("list"));
        assert!(told.borrow().is_empty(), "opening in the saved layout is not a change");

        manager.window.activate_action("manager.view", Some(&"cards".to_variant())).expect("the action");
        manager.window.activate_action("manager.view", Some(&"list".to_variant())).expect("the action");
        assert_eq!(*told.borrow(), [TemplateManagerLayout::Cards, TemplateManagerLayout::List]);

        // With nothing saved it is the cards.
        install(TemplateManagerLayout::default(), |_| {});
        let fresh = manager_with(two());
        assert_eq!(fresh.view_mode.get(), ViewMode::Cards);
        assert_eq!(fresh.stack.visible_child_name().as_deref(), Some("cards"));
    }

    /// Opening the window selects nothing: a card is selected by clicking it.
    #[gtk::test]
    fn opening_the_window_selects_no_template() {
        let manager = manager_with(two());
        manager.window.present();
        for _ in 0..20 {
            while glib::MainContext::default().iteration(false) {}
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(manager.selected_path(), None);
        manager.window.close();
    }

    /// A manager showing these templates.
    fn manager_with(entries: Vec<TemplateEntry>) -> Rc<TemplatesWindow> {
        let manager = TemplatesWindow::build(None);
        *manager.entries.borrow_mut() = entries;
        manager.rebuild_cards();
        manager
    }

    fn two() -> Vec<TemplateEntry> {
        vec![entry("Alpha", "First", None, (612.0, 792.0), 1), entry("Beta", "Second", None, (595.0, 842.0), 2)]
    }

    fn buttons_of(widget: &gtk::Widget, found: &mut Vec<gtk::Button>) {
        if let Some(button) = widget.downcast_ref::<gtk::Button>() {
            found.push(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            buttons_of(&current, found);
            child = current.next_sibling();
        }
    }

    fn find_class(widget: &gtk::Widget, class: &str) -> Option<gtk::Widget> {
        if widget.has_css_class(class) {
            return Some(widget.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = find_class(&current, class) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    /// The labels of a menu's items, one list for each section.
    fn menu_labels(model: &gio::MenuModel) -> Vec<(Option<String>, Vec<String>)> {
        (0..model.n_items())
            .filter_map(|index| {
                let section = model.item_link(index, "section")?;
                let title = model.item_attribute_value(index, "label", None).and_then(|value| value.str().map(str::to_string));
                let items = (0..section.n_items())
                    .filter_map(|item| {
                        section.item_attribute_value(item, "label", None).and_then(|value| value.str().map(str::to_string))
                    })
                    .collect();
                Some((title, items))
            })
            .collect()
    }

    /// The header bar has the search button and the menu, with the view, the sort, New Template and
    /// the templates folder.
    #[gtk::test]
    fn the_header_has_a_search_button_and_a_menu_of_view_sort_new_and_folder() {
        let manager = manager_with(two());
        assert!(!manager.search_bar.is_search_mode());
        manager.search_button.set_active(true);
        assert!(manager.search_bar.is_search_mode(), "the button opens the search");
        manager.search_button.set_active(false);

        let model = manager.menu_button.menu_model().expect("a menu");
        assert_eq!(
            menu_labels(&model),
            vec![
                (Some("View".to_string()), vec!["Cards".to_string(), "List".to_string()]),
                (Some("Sort".to_string()), vec!["Name".to_string(), "Last Updated".to_string()]),
                (None, vec!["Show Template Folder".to_string()]),
            ]
        );
        // New Template is a button of the header, to the left of the menu.
        assert_eq!(manager.new_button.label().as_deref(), Some("New Template"));
        assert!(manager.new_button.parent().is_some() && manager.new_button.parent() == manager.menu_button.parent());
        let siblings: Vec<gtk::Widget> = {
            let mut found = Vec::new();
            let mut child = manager.new_button.parent().and_then(|parent| parent.first_child());
            while let Some(current) = child {
                found.push(current.clone());
                child = current.next_sibling();
            }
            found
        };
        let position = |widget: &gtk::Widget| siblings.iter().position(|sibling| sibling == widget).expect("in the header");
        assert!(
            position(manager.new_button.upcast_ref()) < position(manager.menu_button.upcast_ref()),
            "New Template comes before the menu button, which is last"
        );
        // The Edit and Delete buttons are not in the header any more.
        assert!(manager.edit_button.parent().is_none() && manager.delete_button.parent().is_none());
    }

    /// Closing the search clears what it was filtering, so nothing stays hidden unseen.
    #[gtk::test]
    fn closing_the_search_clears_the_filter() {
        let manager = manager_with(two());
        manager.search_button.set_active(true);
        manager.search.set_text("alp");
        manager.rebuild_cards(); // The search entry sends its change after a short pause.
        assert_eq!(manager.shown.borrow().len(), 1);
        manager.search_button.set_active(false);
        assert_eq!(manager.search.text().as_str(), "");
        assert_eq!(manager.shown.borrow().len(), 2);
    }

    #[gtk::test]
    fn the_view_menu_switches_between_cards_and_a_list() {
        let manager = manager_with(two());
        assert_eq!(manager.stack.visible_child_name().as_deref(), Some("cards"));
        manager.window.activate_action("manager.view", Some(&"list".to_variant())).expect("the action");
        assert_eq!(manager.stack.visible_child_name().as_deref(), Some("list"));
        manager.window.activate_action("manager.view", Some(&"cards".to_variant())).expect("the action");
        assert_eq!(manager.stack.visible_child_name().as_deref(), Some("cards"));
    }

    #[gtk::test]
    fn the_sort_menu_orders_by_name_or_by_last_updated() {
        let manager = manager_with(two());
        let names = |manager: &TemplatesWindow| {
            manager.shown.borrow().iter().map(|path| path.file_stem().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>()
        };
        assert_eq!(names(&manager), ["Alpha", "Beta"]);
        manager.window.activate_action("manager.sort", Some(&"updated".to_variant())).expect("the action");
        assert_eq!(names(&manager), ["Beta", "Alpha"]);
        manager.window.activate_action("manager.sort", Some(&"name".to_variant())).expect("the action");
        assert_eq!(names(&manager), ["Alpha", "Beta"]);
    }

    /// With nothing matching the search, a large icon and a message fill the area.
    #[gtk::test]
    fn a_search_with_no_results_shows_an_icon_and_a_message() {
        let manager = manager_with(two());
        manager.search.set_text("zzz");
        manager.rebuild_cards(); // The search entry sends its change after a short pause.
        assert_eq!(manager.stack.visible_child_name().as_deref(), Some("empty"));
        assert_eq!(manager.empty.title().as_str(), "No templates match");
        assert_eq!(manager.empty.icon_name().as_deref(), Some("edit-find-symbolic"));
        manager.search.set_text("");
        manager.rebuild_cards();
        assert_eq!(manager.stack.visible_child_name().as_deref(), Some("cards"));

        let none = manager_with(Vec::new());
        assert_eq!(none.stack.visible_child_name().as_deref(), Some("empty"));
        assert_eq!(none.empty.title().as_str(), "No templates yet");
    }

    /// Each row has the name, description, paper size and date, and icon buttons for edit, clone and
    /// delete.
    #[gtk::test]
    fn the_list_has_a_row_for_each_template_with_icon_buttons() {
        let manager = manager_with(two());
        let mut rows = 0;
        while let Some(row) = manager.list.row_at_index(rows) {
            let mut buttons = Vec::new();
            buttons_of(row.upcast_ref(), &mut buttons);
            assert_eq!(buttons.len(), 3, "edit, clone and delete");
            assert!(buttons.iter().all(|button| button.label().is_none() && button.icon_name().is_some()), "icons only");
            assert!(buttons[2].has_css_class("error"), "delete is in the danger colour");
            rows += 1;
        }
        assert_eq!(rows, 2);
    }

    /// A card ends with Edit and Clone, with their names, and a Delete icon in the danger style,
    /// all at the right; they show on the selected card.
    #[gtk::test]
    fn a_card_ends_with_edit_clone_and_a_danger_delete_button() {
        let manager = manager_with(two());
        let card = manager.flow.child_at_index(0).and_then(|child| child.child()).expect("a card");
        let actions = find_class(card.upcast_ref(), "template-card-actions").expect("the buttons");
        assert_eq!(actions.halign(), gtk::Align::End, "the buttons are at the right");
        assert_eq!(actions.valign(), gtk::Align::End, "and at the bottom");
        // They are inside the thumbnail's overlay, not below the text.
        let overlay = actions.parent().and_then(|parent| parent.downcast::<gtk::Overlay>().ok()).expect("over the thumbnail");
        assert!(overlay.child().is_some_and(|child| child.is::<gtk::Frame>()), "over the frame that holds the thumbnail");
        let mut buttons = Vec::new();
        buttons_of(&actions, &mut buttons);
        assert_eq!(buttons.len(), 3);
        assert_eq!(buttons[0].label().as_deref(), Some("Edit"));
        assert_eq!(buttons[1].label().as_deref(), Some("Clone"));
        assert!(buttons[2].label().is_none() && buttons[2].icon_name().is_some());
        assert!(buttons[2].has_css_class("destructive-action"));
    }

    /// Selecting in one view selects the same template in the other.
    #[gtk::test]
    fn the_selection_is_the_same_in_the_cards_and_the_list() {
        let manager = manager_with(two());
        manager.flow.select_child(&manager.flow.child_at_index(1).expect("a card"));
        assert_eq!(manager.list.selected_row().map(|row| row.index()), Some(1));
        manager.list.select_row(manager.list.row_at_index(0).as_ref());
        assert_eq!(manager.flow.selected_children().first().map(|child| child.index()), Some(0));
        assert!(manager
            .flow
            .child_at_index(0)
            .and_then(|child| child.child())
            .is_some_and(|card| card.has_css_class(SELECTED_CARD_CLASS)));
    }

    /// The name and orientation the catalog would hold for a page of this size in points.
    fn page_of(size: (f64, f64)) -> (String, Option<String>) {
        let name = if (size.0 - 612.0).abs() < 1.0 || (size.1 - 612.0).abs() < 1.0 { "Letter" } else { "A4" };
        (name.to_string(), Some(String::from(if size.0 > size.1 { "landscape" } else { "portrait" })))
    }

    fn entry(title: &str, description: &str, author: Option<&str>, size: (f64, f64), updated_ms: u64) -> TemplateEntry {
        let (page_size, orientation) = page_of(size);
        TemplateEntry {
            id: title.to_string(),
            path: PathBuf::from(format!("/templates/{title}.akt")),
            summary: Ok(TemplateSummary {
                title: title.to_string(),
                description: description.to_string(),
                author: author.map(str::to_string),
                created_ms: 1,
                updated_ms,
                page_size,
                orientation,
                thumbnail: None,
            }),
        }
    }

    fn broken(name: &str) -> TemplateEntry {
        TemplateEntry { id: name.to_string(), path: PathBuf::from(format!("/templates/{name}.akt")), summary: Err(String::from("not a template")) }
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

    /// The window is there while the templates are read, says when they cannot be, and shows them
    /// when they can. A copy that is made is selected.
    #[gtk::test]
    fn the_templates_are_read_while_the_window_is_up_and_a_failure_is_shown() {
        use crate::template_catalog::tests::{break_catalog, hold_database, mend_catalog, wait_until};
        let (catalog, dir) = crate::template_catalog::tests::catalog("manager");
        crate::template_catalog::install(catalog.clone());
        let invoice = catalog.save(None, &crate::template_storage::tests::template("Invoice", 0, 0), false).unwrap();
        let page = |manager: &TemplatesWindow| manager.stack.visible_child_name().map(|name| name.to_string());

        let busy = hold_database(&catalog);
        let manager = TemplatesWindow::build(None);
        manager.reload();
        manager.reload();
        assert_eq!(page(&manager).as_deref(), Some("loading"));
        drop(busy);
        wait_until(|| page(&manager).as_deref() == Some("cards"));

        break_catalog(&catalog);
        manager.reload();
        assert_eq!(page(&manager).as_deref(), Some("cards"), "they stay until the new ones are there");
        wait_until(|| page(&manager).as_deref() == Some("failed"));
        mend_catalog(&catalog);
        manager.window.activate_action("manager.reload", None).expect("the action of Try Again");
        wait_until(|| page(&manager).as_deref() == Some("cards"));

        manager.select_path(&invoice.path);
        manager.clone_selected();
        manager.clone_selected();
        wait_until(|| manager.shown.borrow().len() == 2);
        assert_ne!(manager.selected_path(), Some(invoice.path), "the copy is selected");
        assert!(manager.selected_path().is_some());
        assert_eq!(catalog.list().unwrap().len(), 2, "a second press while the copy is made does nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
