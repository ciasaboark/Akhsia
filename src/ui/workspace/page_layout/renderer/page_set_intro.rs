//! The new page set view (templates, then a blank page's size), shown inline or in a window.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{
    InsetsV1, LengthV1, PageOrientationV1, PageSetupV1, PageUnitSystemV1, PaperSizeV1,
};
use crate::ui::workspace::page_layout::common::page_templates::PageTemplateV1;

/// What the user chose in the New Page Set dialog.
#[derive(Clone, Debug)]
pub(crate) struct NewPageSetChoice {
    pub(crate) name: String,
    pub(crate) setup: PageSetupV1,
    pub(crate) with_template_content: bool,
    pub(crate) query_index: usize,
}

/// Draws a small silhouette of a page so templates are recognizable at a glance.
fn page_silhouette(setup: &PageSetupV1, with_content: bool) -> gtk::DrawingArea {
    let (mut width, mut height) = setup.paper_size.points().unwrap_or((612.0, 792.0));
    if matches!(setup.orientation, PageOrientationV1::Landscape) && height > width {
        std::mem::swap(&mut width, &mut height);
    }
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

/// Builds the card the user clicks to start from a template.
fn template_card(template: PageTemplateV1, on_pick: Rc<dyn Fn(PageTemplateV1, &gtk::Button)>) -> gtk::Button {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.append(&page_silhouette(&template.setup(), true));
    let title = gtk::Label::new(Some(template.label()));
    title.add_css_class("heading");
    content.append(&title);
    let description = gtk::Label::new(Some(template.description()));
    description.add_css_class("dim-label");
    description.set_wrap(true);
    description.set_max_width_chars(24);
    description.set_justify(gtk::Justification::Center);
    content.append(&description);
    let button = gtk::Button::new();
    button.set_child(Some(&content));
    button.set_width_request(200);
    button.connect_clicked(move |button| on_pick(template, button));
    button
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
#[derive(Clone, Copy, Debug, PartialEq)]
enum Selection {
    None,
    Template(PageTemplateV1),
    Blank,
}

pub(crate) struct NewPageSetViewConfig {
    /// Suggested name for a blank page set.
    pub(crate) default_name: String,
    /// Shows a Name field above the pages (used by the window variant).
    pub(crate) ask_for_name: bool,
    /// Called with the choice when a template is picked or a blank page is created.
    pub(crate) on_create: Rc<dyn Fn(NewPageSetChoice)>,
}

/// Builds the two-page new page set view.
///
/// Page one offers the templates and a button to start from a blank page set. Page two chooses
/// the blank page's size (with a Custom option), units and orientation, with a way back.
/// Returns the view and its "Add Page Set" button, which the caller places (window bar or inline).
pub(crate) fn build_new_page_set_view(config: NewPageSetViewConfig) -> (gtk::Widget, gtk::Button) {
    let NewPageSetViewConfig { default_name, ask_for_name, on_create } = config;
    let selection = Rc::new(RefCell::new(Selection::None));
    let previous_template = Rc::new(RefCell::new(Selection::None));
    let add_button = gtk::Button::with_label("Add Page Set");
    add_button.add_css_class("suggested-action");
    add_button.set_sensitive(false);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_width_request(560);
    let name_entry = gtk::Entry::new();
    name_entry.set_text(&default_name);
    if ask_for_name {
        root.append(&gtk::Label::builder().label("Name").xalign(0.0).build());
        root.append(&name_entry);
    }
    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    stack.set_vhomogeneous(false);
    stack.set_hhomogeneous(false);
    stack.set_interpolate_size(true);
    root.append(&stack);

    let chosen_name = {
        let name_entry = name_entry.clone();
        let default_name = default_name.clone();
        move |fallback: &str| {
            let typed = name_entry.text().trim().to_string();
            if ask_for_name && !typed.is_empty() {
                typed
            } else if ask_for_name {
                default_name.clone()
            } else {
                fallback.to_string()
            }
        }
    };

    // Page one: templates.
    let templates_page = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let title = gtk::Label::new(Some("Create a printable page layout"));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    let subtitle = gtk::Label::new(Some("Start from a template, or add a blank page..."));
    subtitle.add_css_class("dim-label");
    subtitle.set_xalign(0.0);
    templates_page.append(&title);
    templates_page.append(&subtitle);
    let cards = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    cards.set_halign(gtk::Align::Center);
    let card_buttons: Rc<RefCell<Vec<gtk::Button>>> = Rc::new(RefCell::new(Vec::new()));
    // Validity of the current choice decides whether Add Page Set is enabled.
    let update_add: Rc<dyn Fn()> = Rc::new(|| {});
    let update_cell: Rc<RefCell<Rc<dyn Fn()>>> = Rc::new(RefCell::new(update_add));
    for template in PageTemplateV1::ALL {
        let selection = selection.clone();
        let previous_template = previous_template.clone();
        let card_buttons_for_pick = card_buttons.clone();
        let update_cell = update_cell.clone();
        let card = template_card(
            template,
            Rc::new(move |template, picked| {
                *selection.borrow_mut() = Selection::Template(template);
                *previous_template.borrow_mut() = Selection::Template(template);
                for button in card_buttons_for_pick.borrow().iter() {
                    button.remove_css_class("suggested-action");
                }
                picked.add_css_class("suggested-action");
                let update = update_cell.borrow().clone();
                update();
            }),
        );
        card_buttons.borrow_mut().push(card.clone());
        cards.append(&card);
    }
    templates_page.append(&cards);
    let blank = gtk::Button::with_label("Start with a blank page set...");
    blank.add_css_class("flat");
    blank.set_halign(gtk::Align::Center);
    templates_page.append(&blank);
    stack.add_named(&templates_page, Some("templates"));

    // Page two: blank page size.
    let blank_page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let back = gtk::Button::with_label("\u{2190} Back to templates");
    back.add_css_class("flat");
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

    let valid: Rc<dyn Fn() -> bool> = {
        let (size_drop, units_drop, width_spin, height_spin) =
            (size_drop.clone(), units_drop.clone(), width_spin.clone(), height_spin.clone());
        let selection = selection.clone();
        Rc::new(move || match *selection.borrow() {
            Selection::None => false,
            Selection::Template(_) => true,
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
        let (valid, add_button) = (valid.clone(), add_button.clone());
        *update_cell.borrow_mut() = Rc::new(move || add_button.set_sensitive(valid()));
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
            *selection.borrow_mut() = *previous_template.borrow();
            stack.set_visible_child_name("templates");
            let update = update_cell.borrow().clone();
            update();
        });
    }
    add_button.connect_clicked(move |_| {
        if let Selection::Template(template) = *selection.borrow() {
            on_create(NewPageSetChoice {
                name: chosen_name(template.label()),
                setup: template.setup(),
                with_template_content: true,
                query_index: 0,
            });
            return;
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
            name: chosen_name(&default_name),
            setup,
            with_template_content: false,
            query_index: 0,
        });
    });
    (root.upcast(), add_button)
}

/// Builds the inline view shown while a report has no page sets.
pub(crate) fn build_empty_view(on_create: Rc<dyn Fn(NewPageSetChoice)>) -> gtk::Widget {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    let inner = gtk::Box::new(gtk::Orientation::Vertical, 0);
    inner.set_margin_top(20);
    inner.set_margin_bottom(24);
    inner.set_margin_start(28);
    inner.set_margin_end(28);
    let (view, add_button) = build_new_page_set_view(NewPageSetViewConfig {
        default_name: "Page Set 1".to_string(),
        ask_for_name: false,
        on_create,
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
        ask_for_name: true,
        on_create: create_and_close,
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
