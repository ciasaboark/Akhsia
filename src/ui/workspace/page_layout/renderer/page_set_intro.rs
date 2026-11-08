//! First-run intro, empty state, and the New Page Set dialog.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{
    InsetsV1, LengthV1, PageOrientationV1, PageSetupV1, PageUnitSystemV1, PaperSizeV1,
};
use crate::ui::workspace::page_layout::common::page_templates::PageTemplateV1;

thread_local! {
    /// Reports whose intro card the user has already closed this session.
    static DISMISSED_INTROS: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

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
fn template_card(template: PageTemplateV1, on_pick: Rc<dyn Fn(PageTemplateV1)>) -> gtk::Button {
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
    button.connect_clicked(move |_| on_pick(template));
    button
}

/// Builds the centered empty-state card shown when no page sets exist.
fn empty_card(on_add: Rc<dyn Fn()>, on_show_templates: Rc<dyn Fn()>) -> gtk::Widget {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    card.add_css_class("card");
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    card.set_width_request(420);
    let inner = gtk::Box::new(gtk::Orientation::Vertical, 12);
    inner.set_margin_top(28);
    inner.set_margin_bottom(28);
    inner.set_margin_start(28);
    inner.set_margin_end(28);
    let icon = gtk::Image::from_icon_name("x-office-document-symbolic");
    icon.set_pixel_size(48);
    inner.append(&icon);
    let title = gtk::Label::new(Some("No page sets yet"));
    title.add_css_class("title-2");
    inner.append(&title);
    let text = gtk::Label::new(Some(
        "A page set describes a printable page: its size, a title, your data table and anything else you add. Create one to preview, print or export this report as a PDF.",
    ));
    text.set_wrap(true);
    text.set_justify(gtk::Justification::Center);
    text.add_css_class("dim-label");
    inner.append(&text);
    let add = gtk::Button::with_label("Add Page Set");
    add.add_css_class("suggested-action");
    add.add_css_class("pill");
    add.set_halign(gtk::Align::Center);
    add.connect_clicked(move |_| on_add());
    inner.append(&add);
    let templates = gtk::Button::with_label("Show templates");
    templates.add_css_class("flat");
    templates.set_halign(gtk::Align::Center);
    templates.connect_clicked(move |_| on_show_templates());
    inner.append(&templates);
    card.append(&inner);
    card.upcast()
}

/// Builds the empty page-layout view: a closable template intro and the empty-state card.
pub(crate) fn build_empty_view(
    report_id: u64,
    on_template: Rc<dyn Fn(PageTemplateV1)>,
    on_add: Rc<dyn Fn()>,
) -> gtk::Widget {
    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let intro = gtk::Box::new(gtk::Orientation::Vertical, 16);
    intro.add_css_class("card");
    intro.set_halign(gtk::Align::Center);
    intro.set_valign(gtk::Align::Center);
    let intro_inner = gtk::Box::new(gtk::Orientation::Vertical, 16);
    intro_inner.set_margin_top(20);
    intro_inner.set_margin_bottom(24);
    intro_inner.set_margin_start(28);
    intro_inner.set_margin_end(28);
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let heading = gtk::Box::new(gtk::Orientation::Vertical, 4);
    heading.set_hexpand(true);
    let title = gtk::Label::new(Some("Create a printable page layout"));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    let subtitle = gtk::Label::new(Some(
        "Start from a template, or add a blank page set to design everything yourself.",
    ));
    subtitle.add_css_class("dim-label");
    subtitle.set_xalign(0.0);
    heading.append(&title);
    heading.append(&subtitle);
    let close = gtk::Button::from_icon_name("window-close-symbolic");
    close.add_css_class("flat");
    close.set_valign(gtk::Align::Start);
    close.set_tooltip_text(Some("Close"));
    header.append(&heading);
    header.append(&close);
    intro_inner.append(&header);
    let cards = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    for template in PageTemplateV1::ALL {
        cards.append(&template_card(template, on_template.clone()));
    }
    intro_inner.append(&cards);
    let blank = gtk::Button::with_label("Start with a blank page set…");
    blank.add_css_class("flat");
    blank.set_halign(gtk::Align::Center);
    {
        let on_add = on_add.clone();
        blank.connect_clicked(move |_| on_add());
    }
    intro_inner.append(&blank);
    intro.append(&intro_inner);

    let show_templates: Rc<dyn Fn()> = {
        let stack = stack.clone();
        Rc::new(move || stack.set_visible_child_name("intro"))
    };
    stack.add_named(&intro, Some("intro"));
    stack.add_named(&empty_card(on_add, show_templates), Some("empty"));
    {
        let stack = stack.clone();
        close.connect_clicked(move |_| {
            DISMISSED_INTROS.with(|set| set.borrow_mut().insert(report_id));
            stack.set_visible_child_name("empty");
        });
    }
    let dismissed = DISMISSED_INTROS.with(|set| set.borrow().contains(&report_id));
    stack.set_visible_child_name(if dismissed { "empty" } else { "intro" });
    stack.upcast()
}

/// Paper sizes offered for blank page sets.
const BLANK_PAPERS: [(&str, PaperSizeV1); 6] = [
    ("Letter (8.5 x 11 in)", PaperSizeV1::Letter),
    ("Legal (8.5 x 14 in)", PaperSizeV1::Legal),
    ("Tabloid (11 x 17 in)", PaperSizeV1::Tabloid),
    ("A4 (210 x 297 mm)", PaperSizeV1::A4),
    ("A5 (148 x 210 mm)", PaperSizeV1::A5),
    ("A6 (105 x 148 mm)", PaperSizeV1::A6),
];

/// Shows the New Page Set dialog, asking for a name, query, and page size or template.
pub(crate) fn show_new_page_set_dialog(
    parent: Option<&gtk::Window>,
    default_name: String,
    query_names: Vec<String>,
    on_create: Rc<dyn Fn(NewPageSetChoice)>,
) {
    let window = gtk::Window::new();
    window.set_title(Some("New Page Set"));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_default_size(460, -1);
    window.set_resizable(false);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(20);
    content.set_margin_end(20);

    content.append(&gtk::Label::builder().label("Name").xalign(0.0).build());
    let name_entry = gtk::Entry::new();
    name_entry.set_text(&default_name);
    name_entry.set_activates_default(true);
    content.append(&name_entry);

    let query_dropdown = gtk::DropDown::from_strings(
        &query_names.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    if query_names.len() > 1 {
        content.append(&gtk::Label::builder().label("Query").xalign(0.0).build());
        content.append(&query_dropdown);
    }

    content.append(&gtk::Label::builder().label("Page layout").xalign(0.0).build());
    let mut group: Option<gtk::CheckButton> = None;
    let mut template_buttons: Vec<(gtk::CheckButton, PageTemplateV1)> = Vec::new();
    for template in PageTemplateV1::ALL {
        let button = gtk::CheckButton::with_label(&format!(
            "{} - {}",
            template.label(),
            template.description()
        ));
        match &group {
            Some(first) => button.set_group(Some(first)),
            None => {
                button.set_active(true);
                group = Some(button.clone());
            }
        }
        content.append(&button);
        template_buttons.push((button, template));
    }
    let blank_button = gtk::CheckButton::with_label("Blank page - choose a size and design it yourself");
    blank_button.set_group(group.as_ref());
    content.append(&blank_button);

    let blank_options = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    blank_options.set_margin_start(24);
    let paper = gtk::DropDown::from_strings(
        &BLANK_PAPERS.iter().map(|(label, _)| *label).collect::<Vec<_>>(),
    );
    paper.set_hexpand(true);
    let portrait = gtk::CheckButton::with_label("Portrait");
    portrait.set_active(true);
    let landscape = gtk::CheckButton::with_label("Landscape");
    landscape.set_group(Some(&portrait));
    blank_options.append(&paper);
    blank_options.append(&portrait);
    blank_options.append(&landscape);
    blank_options.set_sensitive(false);
    content.append(&blank_options);
    {
        let blank_options = blank_options.clone();
        blank_button.connect_toggled(move |button| blank_options.set_sensitive(button.is_active()));
    }

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.set_margin_top(8);
    let cancel = gtk::Button::with_label("Cancel");
    let create = gtk::Button::with_label("Create");
    create.add_css_class("suggested-action");
    buttons.append(&cancel);
    buttons.append(&create);
    content.append(&buttons);
    window.set_child(Some(&content));
    window.set_default_widget(Some(&create));

    {
        let window = window.clone();
        cancel.connect_clicked(move |_| window.close());
    }
    {
        let window = window.clone();
        create.connect_clicked(move |_| {
            let name = name_entry.text().trim().to_string();
            let name = if name.is_empty() {
                "Page Set".to_string()
            } else {
                name
            };
            let query_index = (query_dropdown.selected() as usize).min(query_names.len().saturating_sub(1));
            let choice = if blank_button.is_active() {
                let paper_size = BLANK_PAPERS
                    .get(paper.selected() as usize)
                    .map(|(_, size)| size.clone())
                    .unwrap_or(PaperSizeV1::Letter);
                let metric = matches!(paper_size, PaperSizeV1::A4 | PaperSizeV1::A5 | PaperSizeV1::A6);
                NewPageSetChoice {
                    name,
                    setup: PageSetupV1 {
                        paper_size,
                        unit_system: if metric {
                            PageUnitSystemV1::Metric
                        } else {
                            PageUnitSystemV1::UsCustomary
                        },
                        orientation: if landscape.is_active() {
                            PageOrientationV1::Landscape
                        } else {
                            PageOrientationV1::Portrait
                        },
                        margins: InsetsV1::all(LengthV1::points(36.0)),
                        background_color: None,
                    },
                    with_template_content: false,
                    query_index,
                }
            } else {
                let template = template_buttons
                    .iter()
                    .find(|(button, _)| button.is_active())
                    .map(|(_, template)| *template)
                    .unwrap_or(PageTemplateV1::LetterPortrait);
                NewPageSetChoice {
                    name,
                    setup: template.setup(),
                    with_template_content: true,
                    query_index,
                }
            };
            window.close();
            on_create(choice);
        });
    }
    window.present();
}
