//! The new page set view (templates, then a blank page's size), shown inline or in a window.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use relm4::gtk::{self, glib};
use relm4::gtk::prelude::*;

use crate::state::{
    InsetsV1, LengthV1, PageOrientationV1, PageSetupV1, PageUnitSystemV1, PaperSizeV1,
};
use crate::state::template::AktFileV1;

use crate::template_storage::{TemplateSummary, page_size_name};
use crate::ui::templates_window::{thumbnail_area, thumbnail_surface};
use crate::ui::workspace::page_layout::common::page_templates::PageTemplateV1;

/// What the user chose in the New Page Set dialog.
#[derive(Clone, Debug)]
pub(crate) struct NewPageSetChoice {
    pub(crate) name: String,
    pub(crate) setup: PageSetupV1,
    pub(crate) with_template_content: bool,
    pub(crate) query_index: usize,
    /// The user's template to build the page set from, already read from its file.
    pub(crate) user_template: Option<Rc<AktFileV1>>,
}

/// Draws a small silhouette of a page so templates are recognizable at a glance.
fn page_silhouette(setup: &PageSetupV1, with_content: bool) -> gtk::DrawingArea {
    let (width, height) = crate::ui::workspace::page_layout::common::geometry::page_size_points(
        setup,
        &crate::state::PageDefinitionV1::default(),
    );
    let scale = 110.0 / width.max(height);
    let (draw_w, draw_h) = ((width * scale).round() as i32, (height * scale).round() as i32);
    let area = gtk::DrawingArea::new();
    area.set_content_width(draw_w + 4);
    area.set_content_height(draw_h + 4);
    area.set_halign(gtk::Align::Center);
    area.set_draw_func(move |_, cr, _, _| {
        let (w, h) = (f64::from(draw_w), f64::from(draw_h));
        cr.translate(2.0, 2.0);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.15);
        cr.rectangle(2.0, 2.0, w, h);
        let _ = cr.fill();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.rectangle(0.0, 0.0, w, h);
        let _ = cr.fill_preserve();
        cr.set_source_rgb(0.65, 0.65, 0.68);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        if !with_content {
            return;
        }
        cr.set_source_rgb(0.35, 0.37, 0.42);
        cr.rectangle(w * 0.1, h * 0.07, w * 0.4, h * 0.04);
        let _ = cr.fill();
        cr.set_source_rgb(0.85, 0.87, 0.9);
        cr.rectangle(w * 0.1, h * 0.17, w * 0.8, h * 0.05);
        let _ = cr.fill();
        cr.set_source_rgb(0.75, 0.77, 0.8);
        cr.set_line_width(0.8);
        let rows = 7;
        for i in 0..rows {
            let y = h * 0.26 + f64::from(i) * h * 0.085;
            cr.move_to(w * 0.1, y);
            cr.line_to(w * 0.9, y);
            let _ = cr.stroke();
        }
        cr.set_source_rgb(0.5, 0.52, 0.56);
        cr.rectangle(w * 0.45, h * 0.92, w * 0.1, h * 0.02);
        let _ = cr.fill();
    });
    area
}

/// Builds the card the user clicks to start from a standard template. It looks like the cards of
/// the user's templates: a picture of the page, the title, and the page size under it.
fn template_card(template: PageTemplateV1, on_pick: Rc<dyn Fn(PageTemplateV1, &gtk::Button)>) -> gtk::Button {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&page_silhouette(&template.setup(), true));
    let title = gtk::Label::new(Some(template.label()));
    title.add_css_class("heading");
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_max_width_chars(18);
    content.append(&title);
    let setup = template.setup();
    let (width, height) = crate::ui::workspace::page_layout::common::geometry::page_size_points(
        &setup,
        &crate::state::PageDefinitionV1::default(),
    );
    let size = gtk::Label::new(Some(&page_size_name((width, height))));
    size.add_css_class("dim-label");
    size.add_css_class("caption");
    content.append(&size);
    let button = gtk::Button::new();
    button.set_child(Some(&content));
    button.set_width_request(STANDARD_CARD_WIDTH_PX);
    button.set_tooltip_text(Some(template.description()));
    button.connect_clicked(move |button| on_pick(template, button));
    button
}

/// The width of a standard template's card, about that of a card in the user's list.
const STANDARD_CARD_WIDTH_PX: i32 = 205;
/// How wide a user template's thumbnail is drawn in the picker, in pixels.
const USER_THUMBNAIL_WIDTH_PX: i32 = 80;
/// The height of the user templates list: about two rows of cards.
const USER_LIST_MAX_HEIGHT_PX: i32 = 385;

/// Builds the card for one of the user's templates.
fn user_template_card(
    summary: &TemplateSummary,
    on_pick: impl Fn(&gtk::Button) + 'static,
) -> gtk::Button {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&thumbnail_area(thumbnail_surface(summary), USER_THUMBNAIL_WIDTH_PX));
    let title = gtk::Label::new(Some(&summary.title));
    title.add_css_class("heading");
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_max_width_chars(18);
    content.append(&title);
    let size = gtk::Label::new(Some(&summary.paper_line()));
    size.add_css_class("dim-label");
    size.add_css_class("caption");
    content.append(&size);
    let button = gtk::Button::new();
    button.set_child(Some(&content));
    button.set_hexpand(false);
    if !summary.description.is_empty() {
        button.set_tooltip_text(Some(&summary.description));
    }
    button.connect_clicked(move |button| on_pick(button));
    button
}

/// A section heading with a rule to its right.
fn section_header(text: &str, trailing: Option<&gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let label = gtk::Label::new(Some(text));
    label.add_css_class("heading");
    row.append(&label);
    let rule = gtk::Separator::new(gtk::Orientation::Horizontal);
    rule.set_hexpand(true);
    rule.set_valign(gtk::Align::Center);
    row.append(&rule);
    if let Some(trailing) = trailing {
        row.append(trailing);
    }
    row
}

/// How wide the starting view is, in pixels.
const VIEW_WIDTH_PX: i32 = 640;

/// Where the user's templates go in the starting view, and what a click on one does.
struct UserTemplates {
    place: gtk::Box,
    search: gtk::SearchEntry,
    choose: Rc<dyn Fn(Selection, &gtk::Button)>,
    card_buttons: Rc<RefCell<Vec<gtk::Button>>>,
    /// Whether the view is in a window of its own, which has to grow for the templates.
    in_dialog: bool,
}

/// Reads the user's templates and shows them when they are there. When they cannot be read, that is
/// said instead, with a way to try again.
fn load_user_templates(view: UserTemplates) {
    clear(&view.place);
    view.place.append(&note("Reading your templates\u{2026}"));
    glib::spawn_future_local(async move {
        match crate::template_catalog::in_background(|catalog| catalog.list()).await {
            Ok(entries) => {
                clear(&view.place);
                let templates: Vec<_> =
                    entries.into_iter().filter_map(|entry| entry.summary.ok().map(|summary| (entry.path, summary))).collect();
                show_user_templates_in(&view, &templates);
            }
            Err(_) => {
                clear(&view.place);
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                let problem = note("Your templates could not be read.");
                problem.remove_css_class("dim-label");
                problem.add_css_class("error");
                let retry = gtk::Button::with_label("Try Again");
                row.append(&problem);
                row.append(&retry);
                let place = view.place.clone();
                let view = RefCell::new(Some(view));
                retry.connect_clicked(move |_| {
                    if let Some(view) = view.borrow_mut().take() {
                        load_user_templates(view);
                    }
                });
                place.append(&row);
            }
        }
    });
}

fn clear(place: &gtk::Box) {
    while let Some(child) = place.first_child() {
        place.remove(&child);
    }
}

/// A quiet line of text in the starting view.
fn note(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("dim-label");
    label.set_xalign(0.0);
    label.set_margin_top(6);
    label.set_margin_bottom(6);
    label
}

/// Shows the user's templates as cards that the search filters, or that there are none.
fn show_user_templates_in(view: &UserTemplates, user_templates: &[(PathBuf, TemplateSummary)]) {
    let UserTemplates { place, search, choose, card_buttons, in_dialog } = view;
    if user_templates.is_empty() {
        place.append(&note("Templates you save from a page set appear here."));
        return;
    }
    search.set_visible(true);
    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_homogeneous(true);
    flow.set_min_children_per_line(2);
    flow.set_max_children_per_line(4);
    flow.set_row_spacing(10);
    flow.set_column_spacing(10);
    flow.set_valign(gtk::Align::Start);
    for (path, summary) in user_templates {
        let (choose, path) = (choose.clone(), path.clone());
        let card = user_template_card(summary, move |picked| choose(Selection::User(path.clone()), picked));
        card_buttons.borrow_mut().push(card.clone());
        flow.append(&card);
    }
    // Typing filters the cards by title and description.
    let haystacks: Rc<Vec<String>> = Rc::new(
        user_templates
            .iter()
            .map(|(_, summary)| format!("{}\n{}", summary.title, summary.description).to_lowercase())
            .collect(),
    );
    let no_match = gtk::Label::new(Some("No templates match the search."));
    no_match.add_css_class("dim-label");
    no_match.set_xalign(0.0);
    no_match.set_visible(false);
    {
        let (search, haystacks) = (search.clone(), haystacks.clone());
        flow.set_filter_func(move |child| {
            let query = search.text().trim().to_lowercase();
            query.is_empty()
                || usize::try_from(child.index()).ok().and_then(|index| haystacks.get(index)).is_some_and(|text| text.contains(&query))
        });
    }
    {
        let (flow, no_match, haystacks) = (flow.clone(), no_match.clone(), haystacks.clone());
        search.connect_search_changed(move |search| {
            flow.invalidate_filter();
            let query = search.text().trim().to_lowercase();
            no_match.set_visible(!query.is_empty() && !haystacks.iter().any(|text| text.contains(&query)));
        });
    }
    place.append(&no_match);
    let user_scroller = gtk::ScrolledWindow::new();
    user_scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    user_scroller.set_propagate_natural_height(true);
    user_scroller.set_max_content_height(USER_LIST_MAX_HEIGHT_PX);
    user_scroller.set_child(Some(&flow));
    place.append(&user_scroller);
    if *in_dialog {
        // The window was made before the templates were there, and only grows for what must fit.
        let (_, wanted, _, _) = flow.measure(gtk::Orientation::Vertical, VIEW_WIDTH_PX);
        user_scroller.set_min_content_height(wanted.min(USER_LIST_MAX_HEIGHT_PX));
    }
}

/// Sizes offered per unit system, ending with Custom.
const US_SIZES: &[(&str, Option<PaperSizeV1>)] = &[
    ("Statement (5.5 x 8.5 in)", Some(PaperSizeV1::Statement)),
    ("Executive (7.25 x 10.5 in)", Some(PaperSizeV1::Executive)),
    ("Letter (8.5 x 11 in)", Some(PaperSizeV1::Letter)),
    ("Legal (8.5 x 14 in)", Some(PaperSizeV1::Legal)),
    ("Tabloid / Ledger (11 x 17 in)", Some(PaperSizeV1::Tabloid)),
    ("Custom", None),
];
const METRIC_SIZES: &[(&str, Option<PaperSizeV1>)] = &[
    ("A6 (105 x 148 mm)", Some(PaperSizeV1::A6)),
    ("A5 (148 x 210 mm)", Some(PaperSizeV1::A5)),
    ("B5 (176 x 250 mm)", Some(PaperSizeV1::B5)),
    ("A4 (210 x 297 mm)", Some(PaperSizeV1::A4)),
    ("B4 (250 x 353 mm)", Some(PaperSizeV1::B4)),
    ("A3 (297 x 420 mm)", Some(PaperSizeV1::A3)),
    ("Custom", None),
];

/// Builds the setup for a blank page from the chosen size, units and orientation.
///
/// A custom size is stored in the chosen units. Orientation decides which side is longer.
pub(crate) fn blank_page_setup(
    paper: Option<PaperSizeV1>,
    metric: bool,
    landscape: bool,
    custom_width: f64,
    custom_height: f64,
) -> PageSetupV1 {
    let unit = |value: f64| {
        if metric {
            LengthV1::millimeters(value)
        } else {
            LengthV1::inches(value)
        }
    };
    let paper_size = paper.unwrap_or_else(|| {
        let (short, long) = (custom_width.min(custom_height), custom_width.max(custom_height));
        let (width, height) = if landscape { (long, short) } else { (short, long) };
        PaperSizeV1::Custom { width: unit(width), height: unit(height) }
    });
    PageSetupV1 {
        paper_size,
        unit_system: if metric { PageUnitSystemV1::Metric } else { PageUnitSystemV1::UsCustomary },
        orientation: if landscape { PageOrientationV1::Landscape } else { PageOrientationV1::Portrait },
        margins: InsetsV1::all(LengthV1::points(36.0)),
        background_color: None,
    }
}

/// What the new page set view needs from its host.
/// What is currently chosen in the new page set view.
#[derive(Clone, Debug, PartialEq)]
enum Selection {
    None,
    Template(PageTemplateV1),
    /// A template file in the user's templates folder.
    User(std::path::PathBuf),
    Blank,
}

pub(crate) struct NewPageSetViewConfig {
    /// Suggested name for a blank page set.
    pub(crate) default_name: String,
    /// Called with the choice when a template is picked or a blank page is created.
    pub(crate) on_create: Rc<dyn Fn(NewPageSetChoice)>,
    /// What the button that makes the choice says.
    pub(crate) add_label: String,
    /// Whether the user's own templates are offered beside the standard ones.
    pub(crate) show_user_templates: bool,
    /// Whether the view is in a window of its own.
    pub(crate) in_dialog: bool,
}

/// Builds the two-page new page set view.
///
/// Page one offers the templates and a button to start from a blank page set. Page two chooses
/// the blank page's size (with a Custom option), units and orientation, with a way back.
/// Returns the view and its "Add Page Set" button, which the caller places (window bar or inline).
pub(crate) fn build_new_page_set_view(config: NewPageSetViewConfig) -> (gtk::Widget, gtk::Button) {
    let NewPageSetViewConfig { default_name, on_create, add_label, show_user_templates, in_dialog } = config;
    let selection = Rc::new(RefCell::new(Selection::None));
    let previous_template = Rc::new(RefCell::new(Selection::None));
    let add_button = gtk::Button::with_label(&add_label);
    add_button.add_css_class("suggested-action");
    add_button.set_sensitive(false);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_width_request(VIEW_WIDTH_PX);
    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    stack.set_vhomogeneous(false);
    stack.set_hhomogeneous(false);
    stack.set_interpolate_size(true);
    // The title stays put while the pages slide under it.
    let title = gtk::Label::new(Some("Create a printable page layout"));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    root.append(&title);
    root.append(&stack);

    // Page one: templates. A button at the top leads to the blank page; the blank page has a
    // button in the same place that leads back.
    let templates_page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let blank = gtk::Button::with_label("Start with a blank page \u{2192}");
    blank.set_valign(gtk::Align::Center);
    let intro = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let intro_text = gtk::Label::new(Some("Start with a template or"));
    intro_text.add_css_class("dim-label");
    intro.append(&intro_text);
    blank.set_hexpand(true);
    blank.set_halign(gtk::Align::End);
    intro.append(&blank);
    templates_page.append(&intro);
    let error_label = gtk::Label::new(None);
    error_label.add_css_class("error");
    error_label.set_xalign(0.0);
    error_label.set_wrap(true);
    error_label.set_visible(false);
    let card_buttons: Rc<RefCell<Vec<gtk::Button>>> = Rc::new(RefCell::new(Vec::new()));
    // Validity of the current choice decides whether Add Page Set is enabled.
    let update_add: Rc<dyn Fn()> = Rc::new(|| {});
    let update_cell: Rc<RefCell<Rc<dyn Fn()>>> = Rc::new(RefCell::new(update_add));
    // Marks one card as the choice, for the built-in and the user's templates alike.
    let choose: Rc<dyn Fn(Selection, &gtk::Button)> = {
        let (selection, previous_template, card_buttons, update_cell, error_label) =
            (selection.clone(), previous_template.clone(), card_buttons.clone(), update_cell.clone(), error_label.clone());
        Rc::new(move |choice, picked| {
            *selection.borrow_mut() = choice.clone();
            *previous_template.borrow_mut() = choice;
            for button in card_buttons.borrow().iter() {
                button.remove_css_class("suggested-action");
            }
            picked.add_css_class("suggested-action");
            error_label.set_visible(false);
            let update = update_cell.borrow().clone();
            update();
        })
    };

    templates_page.append(&section_header("Standard templates", None));
    let cards = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    cards.set_margin_bottom(6);
    for template in PageTemplateV1::ALL {
        let choose = choose.clone();
        let card = template_card(template, Rc::new(move |template, picked| choose(Selection::Template(template), picked)));
        card_buttons.borrow_mut().push(card.clone());
        cards.append(&card);
    }
    let standard_scroller = gtk::ScrolledWindow::new();
    standard_scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
    standard_scroller.set_propagate_natural_height(true);
    standard_scroller.set_child(Some(&cards));
    templates_page.append(&standard_scroller);

    if show_user_templates {
        // The search is there once there is something to search.
        let search = gtk::SearchEntry::new();
        search.set_placeholder_text(Some("Search"));
        search.set_width_chars(18);
        search.set_visible(false);
        templates_page.append(&section_header("User templates", Some(search.upcast_ref())));
        let place = gtk::Box::new(gtk::Orientation::Vertical, 12);
        templates_page.append(&place);
        load_user_templates(UserTemplates { place, search, choose: choose.clone(), card_buttons: card_buttons.clone(), in_dialog });
    }
    templates_page.append(&error_label);
    stack.add_named(&templates_page, Some("templates"));

    // Page two: blank page size.
    let blank_page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let back = gtk::Button::with_label("\u{2190} Back to templates");
    back.set_halign(gtk::Align::Start);
    blank_page.append(&back);

    let size_model = gtk::StringList::new(&[]);
    let size_drop = gtk::DropDown::new(Some(size_model.clone()), gtk::Expression::NONE);
    size_drop.set_hexpand(true);
    let units_drop = gtk::DropDown::from_strings(&["Inches (US Customary)", "Millimeters (Metric)"]);
    units_drop.set_hexpand(true);
    let selectors = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    selectors.append(&size_drop);
    selectors.append(&units_drop);
    blank_page.append(&selectors);

    let portrait = gtk::CheckButton::with_label("Portrait");
    portrait.set_active(true);
    let landscape = gtk::CheckButton::with_label("Landscape");
    landscape.set_group(Some(&portrait));
    let orientation = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    orientation.append(&portrait);
    orientation.append(&landscape);
    blank_page.append(&orientation);

    let width_spin = gtk::SpinButton::with_range(0.0, 2000.0, 0.25);
    width_spin.set_digits(2);
    let height_spin = gtk::SpinButton::with_range(0.0, 2000.0, 0.25);
    height_spin.set_digits(2);
    let unit_label_w = gtk::Label::new(Some("in"));
    let unit_label_h = gtk::Label::new(Some("in"));
    let custom_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    custom_row.append(&gtk::Label::new(Some("Width:")));
    custom_row.append(&width_spin);
    custom_row.append(&unit_label_w);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    custom_row.append(&spacer);
    custom_row.append(&gtk::Label::new(Some("Height:")));
    custom_row.append(&height_spin);
    custom_row.append(&unit_label_h);
    custom_row.set_visible(false);
    blank_page.append(&custom_row);

    stack.add_named(&blank_page, Some("blank"));

    // Keep the size list, the custom row and its unit labels in step with the units.
    let refresh = {
        let (size_model, size_drop, units_drop) = (size_model.clone(), size_drop.clone(), units_drop.clone());
        let (width_spin, height_spin) = (width_spin.clone(), height_spin.clone());
        let (unit_label_w, unit_label_h, custom_row) = (unit_label_w.clone(), unit_label_h.clone(), custom_row.clone());
        let updating = Rc::new(Cell::new(false));
        let previous_units_known = Rc::new(Cell::new(false));
        Rc::new(move |units_changed: bool| {
            if updating.replace(true) {
                return;
            }
            let metric = units_drop.selected() == 1;
            if units_changed {
                // Keep the current size when the new units offer it; Custom works in both.
                // Only a size that does not exist in the new units falls back to the default.
                let old_sizes = if metric { US_SIZES } else { METRIC_SIZES };
                let previous = old_sizes
                    .get(size_drop.selected() as usize)
                    .map(|(_, paper)| paper.clone());
                let new_sizes = if metric { METRIC_SIZES } else { US_SIZES };
                let keep = previous.and_then(|paper| new_sizes.iter().position(|(_, candidate)| *candidate == paper));
                while size_model.n_items() > 0 {
                    size_model.remove(0);
                }
                for (label, _) in new_sizes.iter() {
                    size_model.append(label);
                }
                size_drop.set_selected(keep.unwrap_or(if metric { 2 } else { 0 }) as u32);
                // Custom dimensions keep their value, converted to the new units.
                let (factor, unit) = if metric { (25.4, "mm") } else { (1.0 / 25.4, "in") };
                if previous_units_known.replace(true) {
                    width_spin.set_value((width_spin.value() * factor * 100.0).round() / 100.0);
                    height_spin.set_value((height_spin.value() * factor * 100.0).round() / 100.0);
                } else if metric {
                    width_spin.set_value(105.0);
                    height_spin.set_value(95.0);
                } else {
                    width_spin.set_value(4.0);
                    height_spin.set_value(4.0);
                }
                unit_label_w.set_text(unit);
                unit_label_h.set_text(unit);
            }
            let sizes = if metric { METRIC_SIZES } else { US_SIZES };
            let custom = sizes
                .get(size_drop.selected() as usize)
                .is_some_and(|(_, paper)| paper.is_none());
            custom_row.set_visible(custom);
            updating.set(false);
        })
    };
    {
        let refresh = refresh.clone();
        units_drop.connect_selected_notify(move |_| refresh(true));
    }
    {
        let refresh = refresh.clone();
        size_drop.connect_selected_notify(move |_| refresh(false));
    }
    refresh(true);

    // Set while the chosen template is being read, so it is not added twice.
    let opening = Rc::new(Cell::new(false));
    let valid: Rc<dyn Fn() -> bool> = {
        let (size_drop, units_drop, width_spin, height_spin) =
            (size_drop.clone(), units_drop.clone(), width_spin.clone(), height_spin.clone());
        let selection = selection.clone();
        Rc::new(move || match &*selection.borrow() {
            Selection::None => false,
            Selection::Template(_) | Selection::User(_) => true,
            Selection::Blank => {
                let sizes = if units_drop.selected() == 1 { METRIC_SIZES } else { US_SIZES };
                let custom = sizes.get(size_drop.selected() as usize).is_some_and(|(_, paper)| paper.is_none());
                // A custom size needs a real width and height; blank or zero is not allowed.
                let positive = |spin: &gtk::SpinButton| spin.text().trim().parse::<f64>().is_ok_and(|value| value > 0.0);
                !custom || (positive(&width_spin) && positive(&height_spin))
            }
        })
    };
    {
        let (valid, add_button, opening) = (valid.clone(), add_button.clone(), opening.clone());
        *update_cell.borrow_mut() = Rc::new(move || add_button.set_sensitive(!opening.get() && valid()));
    }
    for spin in [&width_spin, &height_spin] {
        let update_cell = update_cell.clone();
        spin.connect_changed(move |_| {
            let update = update_cell.borrow().clone();
            update();
        });
    }
    for drop in [&size_drop, &units_drop] {
        let update_cell = update_cell.clone();
        drop.connect_selected_notify(move |_| {
            let update = update_cell.borrow().clone();
            update();
        });
    }
    {
        let (stack, selection, update_cell) = (stack.clone(), selection.clone(), update_cell.clone());
        blank.connect_clicked(move |_| {
            *selection.borrow_mut() = Selection::Blank;
            stack.set_visible_child_name("blank");
            let update = update_cell.borrow().clone();
            update();
        });
    }
    {
        let (stack, selection, previous_template, update_cell) =
            (stack.clone(), selection.clone(), previous_template.clone(), update_cell.clone());
        back.connect_clicked(move |_| {
            *selection.borrow_mut() = previous_template.borrow().clone();
            stack.set_visible_child_name("templates");
            let update = update_cell.borrow().clone();
            update();
        });
    }
    add_button.connect_clicked(move |add_button| {
        let chosen = selection.borrow().clone();
        match chosen {
            Selection::Template(template) => {
                on_create(NewPageSetChoice {
                    name: template.label().to_string(),
                    setup: template.setup(),
                    with_template_content: true,
                    query_index: 0,
                    user_template: None,
                });
                return;
            }
            Selection::User(path) => {
                if opening.replace(true) {
                    return;
                }
                let update = update_cell.borrow().clone();
                update();
                error_label.set_visible(false);
                let (opening, on_create, error_label, add_button) =
                    (opening.clone(), on_create.clone(), error_label.clone(), add_button.clone());
                glib::spawn_future_local(async move {
                    let opened = crate::template_catalog::in_background(move |catalog| {
                        let id = catalog.id_of(&path)?;
                        catalog.open(&id).map(|opened| opened.file)
                    })
                    .await;
                    opening.set(false);
                    update();
                    // The view may have been closed or left while the template was read.
                    if !add_button.root().is_some_and(|root| root.is_visible()) {
                        return;
                    }
                    match opened {
                        Ok(file) => {
                            let layout = &file.page_layout;
                            let setup = layout
                                .page_definitions
                                .first()
                                .and_then(|page| page.setup.clone())
                                .unwrap_or_else(|| layout.page_setup.clone());
                            on_create(NewPageSetChoice {
                                name: file.template.title.clone(),
                                setup,
                                with_template_content: true,
                                query_index: 0,
                                user_template: Some(Rc::new(file)),
                            });
                        }
                        Err(message) => {
                            error_label.set_text(&message);
                            error_label.set_visible(true);
                        }
                    }
                });
                return;
            }
            Selection::None | Selection::Blank => {}
        }
        let metric = units_drop.selected() == 1;
        let sizes = if metric { METRIC_SIZES } else { US_SIZES };
        let paper = sizes
            .get(size_drop.selected() as usize)
            .and_then(|(_, paper)| paper.clone());
        let setup = blank_page_setup(
            paper,
            metric,
            landscape.is_active(),
            width_spin.value(),
            height_spin.value(),
        );
        on_create(NewPageSetChoice {
            name: default_name.clone(),
            setup,
            with_template_content: false,
            query_index: 0,
            user_template: None,
        });
    });
    (root.upcast(), add_button)
}

/// Builds the inline view shown while a report has no page sets.
pub(crate) fn build_empty_view(on_create: Rc<dyn Fn(NewPageSetChoice)>) -> gtk::Widget {
    build_empty_view_with(on_create, "Add Page Set", true)
}

/// Builds the inline starting view with its own button text, and with or without the user's
/// templates. A template editor starts from the standard templates or a blank page; copying one of
/// the user's templates is done from the template manager.
pub(crate) fn build_empty_view_with(
    on_create: Rc<dyn Fn(NewPageSetChoice)>,
    add_label: &str,
    show_user_templates: bool,
) -> gtk::Widget {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    // Fill the panel so the centering applies to the whole of it, not to the top of a short box.
    card.set_hexpand(true);
    card.set_vexpand(true);
    let inner = gtk::Box::new(gtk::Orientation::Vertical, 0);
    inner.set_margin_top(20);
    inner.set_margin_bottom(24);
    inner.set_margin_start(28);
    inner.set_margin_end(28);
    let (view, add_button) = build_new_page_set_view(NewPageSetViewConfig {
        default_name: "Page Set 1".to_string(),
        on_create,
        add_label: add_label.to_string(),
        show_user_templates,
        in_dialog: false,
    });
    inner.append(&view);
    add_button.set_halign(gtk::Align::End);
    inner.append(&add_button);
    card.append(&inner);
    card.upcast()
}

/// Shows the New Page Set window, closable with Escape.
pub(crate) fn show_new_page_set_dialog(
    parent: Option<&gtk::Window>,
    default_name: String,
    on_create: Rc<dyn Fn(NewPageSetChoice)>,
) {
    let window = gtk::Window::new();
    window.set_title(Some("New Page Set"));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_default_size(640, -1);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(20);
    content.set_margin_end(20);
    let create_and_close: Rc<dyn Fn(NewPageSetChoice)> = {
        let window = window.clone();
        Rc::new(move |choice| {
            window.close();
            on_create(choice);
        })
    };
    let (view, add_button) = build_new_page_set_view(NewPageSetViewConfig {
        default_name,
        on_create: create_and_close,
        add_label: "Add Page Set".to_string(),
        show_user_templates: true,
        in_dialog: true,
    });
    content.append(&view);
    // Cancel at the left and the action at the right.
    let header = gtk::HeaderBar::new();
    crate::ui::dialog_header::add_cancel_closing(&header, &window);
    header.pack_end(&add_button);
    window.set_titlebar(Some(&header));
    window.set_child(Some(&content));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let window = window.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                window.close();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window.present();
}

#[cfg(test)]
mod tests {
    use super::blank_page_setup;
    use relm4::gtk::{self, prelude::*};

    fn labels(widget: &gtk::Widget, found: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            found.push(label.text().to_string());
        }
        if let Some(button) = widget.downcast_ref::<gtk::Button>()
            && let Some(text) = button.label()
        {
            found.push(text.to_string());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            labels(&current, found);
            child = current.next_sibling();
        }
    }

    /// The main window's view offers the user's templates and says "Add Page Set"; a template
    /// editor's says "Create Template" and offers the standard templates and a blank page only.
    #[gtk::test]
    fn the_starting_view_can_leave_out_the_users_templates_and_name_its_button() {
        let nothing: std::rc::Rc<dyn Fn(super::NewPageSetChoice)> = std::rc::Rc::new(|_| {});
        let mut main = Vec::new();
        labels(&super::build_empty_view(nothing.clone()), &mut main);
        assert!(main.iter().any(|text| text == "Add Page Set"));
        assert!(main.iter().any(|text| text == "User templates"));

        let mut editor = Vec::new();
        labels(&super::build_empty_view_with(nothing, "Create Template", false), &mut editor);
        assert!(editor.iter().any(|text| text == "Create Template"));
        assert!(!editor.iter().any(|text| text == "Add Page Set"));
        assert!(!editor.iter().any(|text| text == "User templates"));
        assert!(editor.iter().any(|text| text == "Standard templates"));
    }

    fn find_button(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>().filter(|button| button.label().as_deref() == Some(label)) {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = find_button(&current, label) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    /// The user's templates arrive while the view is up. When they cannot be read the view says so,
    /// and Try Again reads them.
    #[gtk::test]
    fn the_users_templates_arrive_later_and_a_failure_can_be_tried_again() {
        use crate::template_catalog::tests::{break_catalog, mend_catalog, wait_until};
        let (catalog, dir) = crate::template_catalog::tests::catalog("picker");
        crate::template_catalog::install(catalog.clone());
        catalog.save(None, &crate::template_storage::tests::template("Invoice", 0, 0), false).unwrap();
        let shows = |view: &gtk::Widget, wanted: &str| {
            let mut found = Vec::new();
            labels(view, &mut found);
            found.iter().any(|text| text == wanted)
        };
        let nothing: std::rc::Rc<dyn Fn(super::NewPageSetChoice)> = std::rc::Rc::new(|_| {});

        break_catalog(&catalog);
        let view = super::build_empty_view(nothing);
        assert!(shows(&view, "Reading your templates\u{2026}"), "the view is there before the templates are");
        wait_until(|| shows(&view, "Your templates could not be read."));

        mend_catalog(&catalog);
        find_button(&view, "Try Again").expect("a way to try again").emit_clicked();
        wait_until(|| shows(&view, "Invoice"));
        assert!(!shows(&view, "Your templates could not be read."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The New Page Set window is made before the templates have been read, and grows to show them.
    #[gtk::test]
    fn the_new_page_set_window_has_room_for_the_users_templates() {
        use crate::template_catalog::tests::{hold_database, wait_until};
        let (catalog, dir) = crate::template_catalog::tests::catalog("picker-room");
        crate::template_catalog::install(catalog.clone());
        catalog.save(None, &crate::template_storage::tests::template("Invoice", 0, 0), false).unwrap();
        for wait in [false, true] {
            let busy = wait.then(|| hold_database(&catalog));
            super::show_new_page_set_dialog(None, String::from("Page Set 1"), std::rc::Rc::new(|_| {}));
            let window = gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|window| window.downcast::<gtk::Window>().ok())
                .find(|window| window.is_visible() && window.title().as_deref() == Some("New Page Set"))
                .expect("the window");
            if wait {
                wait_until(|| window.height() > 0);
            }
            drop(busy);
            wait_until(|| find_flow(window.upcast_ref()).is_some_and(|flow| flow.height() > 0));
            let flow = find_flow(window.upcast_ref()).unwrap();
            let scroller = flow.ancestor(gtk::ScrolledWindow::static_type()).unwrap();
            wait_until(|| scroller.height() >= flow.height());
            window.close();
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn find_flow(widget: &gtk::Widget) -> Option<gtk::FlowBox> {
        if let Some(flow) = widget.downcast_ref::<gtk::FlowBox>() {
            return Some(flow.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = find_flow(&current) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    use crate::state::{PageUnitSystemV1, PaperSizeV1, length_to_points};

    #[test]
    fn custom_sizes_follow_orientation_and_units() {
        let portrait = blank_page_setup(None, true, false, 150.0, 100.0);
        assert_eq!(portrait.unit_system, PageUnitSystemV1::Metric);
        let PaperSizeV1::Custom { width, height } = portrait.paper_size else { panic!("custom") };
        assert!(length_to_points(width) < length_to_points(height));
        let landscape = blank_page_setup(None, false, true, 4.0, 6.0);
        let PaperSizeV1::Custom { width, height } = landscape.paper_size else { panic!("custom") };
        assert!(length_to_points(width) > length_to_points(height));
        assert_eq!(blank_page_setup(Some(PaperSizeV1::A4), true, false, 0.0, 0.0).paper_size, PaperSizeV1::A4);
    }
}
