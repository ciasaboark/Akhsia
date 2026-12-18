//! The shared look of the format reference windows (dates, numbers and durations).
//!
//! Each reference is one window for the whole application. It is not modal, so it stays open
//! beside Preferences or the page editor while a format is typed, and asking for it again brings
//! the open one to the front.
//!
//! Every table has the same three columns. The first and last have a fixed width, worked out from
//! the longest text in them, and their text wraps inside it; only the middle column takes the rest
//! of the window. So a long description can wrap but never pushes the other columns over, however
//! wide the window is.

use std::cell::RefCell;
use std::thread::LocalKey;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

/// The slot that remembers one reference window, so there is only ever one of each.
pub(crate) type WindowSlot = RefCell<Option<glib::WeakRef<gtk::Window>>>;

/// One row of a reference table.
pub(crate) struct ReferenceRow {
    /// What the user types: a token or a template.
    pub(crate) token: String,
    /// What it does.
    pub(crate) meaning: String,
    /// A value and what it is shown as.
    pub(crate) example: String,
}

impl ReferenceRow {
    pub(crate) fn new(token: impl Into<String>, meaning: impl Into<String>, example: impl Into<String>) -> Self {
        Self { token: token.into(), meaning: meaning.into(), example: example.into() }
    }
}

/// One titled table of a reference window.
pub(crate) struct ReferenceSection {
    pub(crate) title: String,
    /// The headings of the three columns.
    pub(crate) headings: [&'static str; 3],
    pub(crate) rows: Vec<ReferenceRow>,
}

/// What a reference window shows.
pub(crate) struct ReferenceContent {
    pub(crate) title: &'static str,
    pub(crate) intro: String,
    pub(crate) sections: Vec<ReferenceSection>,
}

/// Opens the window kept in `slot`, or brings it to the front when it is already open.
///
/// `anchor` is any widget in the window the user is working in; the reference stays on top of that
/// window. `content` is only called when a window has to be built.
pub(crate) fn show(
    slot: &'static LocalKey<WindowSlot>,
    anchor: &impl IsA<gtk::Widget>,
    content: impl FnOnce() -> ReferenceContent,
) {
    let open = slot.with(|slot| slot.borrow().as_ref().and_then(|window| window.upgrade()));
    if let Some(window) = open {
        window.present();
        return;
    }
    let parent = anchor.root().and_then(|root| root.downcast::<gtk::Window>().ok());
    let window = build_window(parent.as_ref(), &content(), slot);
    slot.with(|slot| *slot.borrow_mut() = Some(window.downgrade()));
    window.present();
}

/// Builds the small button that opens a reference; place it to the right of a format entry.
pub(crate) fn reference_button(tooltip: &str, open: impl Fn(&gtk::Button) + 'static) -> gtk::Button {
    let button = gtk::Button::from_icon_name("dialog-question-symbolic");
    button.set_tooltip_text(Some(tooltip));
    button.set_valign(gtk::Align::Center);
    button.add_css_class("flat");
    button.connect_clicked(move |button| open(button));
    button
}

/// The most characters a fixed column is given; longer text wraps inside it.
const TOKEN_COLUMN_MAX_CHARS: i32 = 18;
const EXAMPLE_COLUMN_MAX_CHARS: i32 = 22;

fn build_window(parent: Option<&gtk::Window>, content: &ReferenceContent, slot: &'static LocalKey<WindowSlot>) -> gtk::Window {
    let window = gtk::Window::builder().title(content.title).default_width(620).default_height(700).build();
    if let Some(parent) = parent {
        window.set_transient_for(Some(parent));
        window.set_destroy_with_parent(true);
    }

    let page = gtk::Box::new(gtk::Orientation::Vertical, 18);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);

    let intro = gtk::Label::new(Some(&content.intro));
    intro.set_wrap(true);
    intro.set_xalign(0.0);
    page.append(&intro);

    // One width for each outer column in every table, so the columns line up from one section to
    // the next. Measured in characters of the longest text, not guessed.
    let longest = |text: fn(&ReferenceRow) -> &str| {
        content
            .sections
            .iter()
            .flat_map(|section| section.rows.iter())
            .map(|row| text(row).chars().count() as i32)
            .max()
            .unwrap_or(0)
    };
    let widths = ColumnWidths {
        token: longest(|row| &row.token).clamp(5, TOKEN_COLUMN_MAX_CHARS),
        example: longest(|row| &row.example).clamp(10, EXAMPLE_COLUMN_MAX_CHARS),
        // The headings use a smaller font, so their "characters" are narrower; sharing a size group
        // makes every heading as wide as the column below it.
        token_group: gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal),
        example_group: gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal),
    };
    for section in &content.sections {
        page.append(&section_table(section, &widths));
    }

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_child(Some(&page));
    window.set_child(Some(&scroller));

    // The handler finds its window through the controller instead of capturing it, because a
    // window that holds a handler that holds the window is never freed.
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(|controller, key, _, _| {
        if key == gtk::gdk::Key::Escape
            && let Some(window) = controller.widget().and_then(|widget| widget.downcast::<gtk::Window>().ok())
        {
            window.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    // A closed window is forgotten at once, so the next request builds a new one.
    window.connect_destroy(move |_| slot.with(|slot| *slot.borrow_mut() = None));
    window
}

/// The fixed widths, in characters, of the first and last column, and the groups that keep every
/// cell of a column the same width.
#[derive(Clone)]
struct ColumnWidths {
    token: i32,
    example: i32,
    token_group: gtk::SizeGroup,
    example_group: gtk::SizeGroup,
}

fn section_table(section: &ReferenceSection, widths: &ColumnWidths) -> gtk::Box {
    let block = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let heading = gtk::Label::new(Some(&section.title));
    heading.set_xalign(0.0);
    heading.add_css_class("title-3");
    block.append(&heading);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    let [token, meaning, example] = section.headings;
    list.append(&table_row(token, meaning, example, widths, true));
    for row in &section.rows {
        list.append(&table_row(&row.token, &row.meaning, &row.example, widths, false));
    }
    block.append(&list);
    block
}

fn table_row(token: &str, meaning: &str, example: &str, widths: &ColumnWidths, is_header: bool) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_selectable(false);
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    content.set_margin_top(7);
    content.set_margin_bottom(7);
    content.set_margin_start(12);
    content.set_margin_end(12);

    // `fixed` is the column's width in characters, or `None` for the column that takes the rest.
    let cell = |text: &str, fixed: Option<i32>, monospace: bool| {
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.set_yalign(0.0);
        label.set_wrap(true);
        match fixed {
            Some(chars) => {
                // The least and the most are the same, so the column is exactly this wide.
                label.set_width_chars(chars);
                label.set_max_width_chars(chars);
                label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                label.set_hexpand(false);
            }
            None => {
                // May be squeezed down to a few words; takes whatever the window has left.
                label.set_width_chars(12);
                label.set_max_width_chars(80);
                label.set_wrap_mode(gtk::pango::WrapMode::Word);
                label.set_hexpand(true);
            }
        }
        // Tokens and examples can be selected and copied into a format.
        label.set_selectable(!is_header);
        if is_header {
            label.add_css_class("dim-label");
            label.add_css_class("caption-heading");
        } else if monospace {
            label.add_css_class("monospace");
        }
        label
    };
    let token_cell = cell(token, Some(widths.token), true);
    let example_cell = cell(example, Some(widths.example), false);
    widths.token_group.add_widget(&token_cell);
    widths.example_group.add_widget(&example_cell);
    content.append(&token_cell);
    content.append(&cell(meaning, None, false));
    content.append(&example_cell);
    row.set_child(Some(&content));
    row
}
