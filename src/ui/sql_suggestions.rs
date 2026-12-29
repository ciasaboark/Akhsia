//! The list of suggestions of the SQL editor. It can hold thousands of names, of which only the rows in view are drawn.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk::{self, gio, glib, pango, prelude::*};

/// How many rows are in view. The others are reached by scrolling.
const ROWS: u32 = 12;
/// How wide the list gets at most, without the space beside the names. Longer ones are cut in the middle.
const MOST_WIDTH: i32 = 560;
/// The space beside and above a name.
const MARGINS: (i32, i32) = (10, 6);

/// One row of the list.
#[derive(Clone, Debug, Default)]
pub(super) struct Suggestion {
    /// What is inserted.
    pub(super) name: String,
    /// What is shown after it in a lighter colour.
    pub(super) detail: String,
}

impl From<String> for Suggestion {
    fn from(name: String) -> Self {
        Self { name, detail: String::new() }
    }
}

#[derive(Clone)]
pub(super) struct Suggestions {
    pub(super) root: gtk::ScrolledWindow,
    view: gtk::ListView,
    names: gio::ListStore,
    selection: gtk::SingleSelection,
    /// Whether the user chose the one that is selected, and not this.
    is_picked: Rc<Cell<bool>>,
}

impl Suggestions {
    /// `choose` gets the name that is clicked.
    pub(super) fn new(choose: impl Fn(&str) + Clone + 'static) -> Self {
        let names = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::builder().model(&names).autoselect(false).can_unselect(true).build();
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
            let label = gtk::Label::builder().xalign(0.0).ellipsize(pango::EllipsizeMode::Middle).build();
            label.set_margin_start(MARGINS.0);
            label.set_margin_end(MARGINS.0);
            label.set_margin_top(MARGINS.1);
            label.set_margin_bottom(MARGINS.1);
            // The label's own margins do not take clicks, so the box around it does.
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            label.set_hexpand(true);
            row.append(&label);
            let click = gtk::GestureClick::new();
            let (choose, clicked) = (choose.clone(), item.downgrade());
            click.connect_released(move |_, _, _, _| {
                if let Some(name) = clicked.upgrade().and_then(|item| suggestion_of(&item.item()?)) {
                    choose(&name.name);
                }
            });
            row.add_controller(click);
            item.set_child(Some(&row));
        });
        factory.connect_bind(|_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
            let label = item.child().and_then(|row| row.first_child()).and_downcast::<gtk::Label>();
            if let (Some(label), Some(found)) = (label, item.item().and_then(|found| suggestion_of(&found))) {
                let [name, detail] = [&found.name, &found.detail].map(|text| glib::markup_escape_text(text));
                label.set_markup(&format!("{name}<span alpha=\"55%\">{detail}</span>"));
            }
        });
        let view = gtk::ListView::new(Some(selection.clone()), Some(factory));
        view.add_css_class("sql-keyword-completion-list");
        let root = gtk::ScrolledWindow::builder()
            .child(&view)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            // The keyboard stays with the editor, also after a click on the scroll bar.
            .can_focus(false)
            .build();
        Self { root, view, names, selection, is_picked: Rc::default() }
    }

    /// Shows `names`. With `keep`, the one that the user chose stays selected if it is still there. Otherwise the first is
    /// with `select_first`, or none.
    pub(super) fn show(&self, names: &[Suggestion], select_first: bool, keep: bool) {
        let picked = self.selected().filter(|_| keep && self.is_picked.get());
        let picked = picked.and_then(|picked| names.iter().position(|found| found.name == picked));
        self.is_picked.set(picked.is_some());
        let rows: Vec<glib::BoxedAnyObject> = names.iter().cloned().map(glib::BoxedAnyObject::new).collect();
        self.names.splice(0, self.names.n_items(), &rows);
        let longest = names.iter().max_by_key(|found| found.name.chars().count() + found.detail.chars().count()).map(|found| format!("{}{}", found.name, found.detail));
        let (width, height) = self.view.create_pango_layout(Some(longest.as_deref().unwrap_or_default())).pixel_size();
        // Always the width of the longest name, and not of those in view, so that it stays the same while scrolling.
        // Set on the list, because a scrolled window that never scrolls sideways ignores its own.
        self.view.set_width_request(width.min(MOST_WIDTH) + 2 * MARGINS.0 + 4);
        let row = self.view.first_child().map_or(0, |row| row.measure(gtk::Orientation::Vertical, -1).1).max(height + 2 * MARGINS.1);
        self.root.set_max_content_height(row * ROWS as i32);
        // A scroll bar has a height of its own, which is more than that of a single row.
        let scrolls = self.names.n_items() > ROWS;
        self.root.set_vscrollbar_policy(if scrolls { gtk::PolicyType::Automatic } else { gtk::PolicyType::Never });
        self.selection.set_selected(gtk::INVALID_LIST_POSITION);
        match picked {
            Some(picked) => self.select(picked as u32),
            None if select_first => self.select(0),
            None if !names.is_empty() => self.view.scroll_to(0, gtk::ListScrollFlags::NONE, None),
            None => {}
        }
    }

    /// Selects none, as when other names may follow.
    pub(super) fn unselect(&self) {
        self.is_picked.set(false);
        self.selection.set_selected(gtk::INVALID_LIST_POSITION);
    }

    /// The name that is selected.
    pub(super) fn selected(&self) -> Option<String> {
        self.selection.selected_item().and_then(|found| suggestion_of(&found)).map(|found| found.name)
    }

    /// Selects the name that is `rows` further down, or up when negative, and brings it into view. When none is selected
    /// it starts with the first.
    pub(super) fn move_by(&self, rows: i32) {
        if self.names.n_items() > 0 {
            let next = match self.selection.selected() {
                gtk::INVALID_LIST_POSITION => 0,
                selected => selected.saturating_add_signed(rows).min(self.names.n_items() - 1),
            };
            self.is_picked.set(true);
            self.select(next);
        }
    }

    /// The same by as many rows as are in view.
    pub(super) fn move_page(&self, pages: i32) {
        self.move_by(pages * (ROWS as i32 - 1));
    }

    fn select(&self, position: u32) {
        if position < self.names.n_items() {
            self.view.scroll_to(position, gtk::ListScrollFlags::SELECT, None);
        }
    }
}

fn suggestion_of(item: &glib::Object) -> Option<Suggestion> {
    item.downcast_ref::<glib::BoxedAnyObject>().map(|found| found.borrow::<Suggestion>().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gtk::test]
    fn all_names_can_be_reached_and_only_some_are_drawn() {
        let list = Suggestions::new(|_| {});
        let window = gtk::Window::builder().child(&list.root).build();
        window.present();
        list.move_by(1);
        assert_eq!(list.selected(), None);

        let names: Vec<Suggestion> = (0..5000).map(|number| format!("table_{number}").into()).collect();
        let name = |number: usize| Some(format!("table_{number}"));
        list.show(&names, true, false);
        assert_eq!(list.selected(), name(0));
        list.move_by(-1);
        assert_eq!(list.selected(), name(0));
        list.move_page(1);
        assert_eq!(list.selected(), name(11));
        list.move_by(i32::MAX);
        assert_eq!(list.selected(), name(4999));
        list.move_by(1);
        assert_eq!(list.selected(), name(4999));
        let drawn = std::iter::successors(list.view.first_child(), |row| row.next_sibling()).count();
        assert!(drawn < 1000, "{drawn} rows");

        // The list is as wide as its longest name, up to a limit.
        let width_with = |length: usize| {
            list.show(&[String::from("a").into(), "x".repeat(length).into()], true, false);
            list.root.measure(gtk::Orientation::Horizontal, -1).0
        };
        let [narrow, wide, widest] = [10, 40, 400].map(width_with);
        assert!(narrow < wide && wide < widest && widest <= MOST_WIDTH + 40, "{narrow} {wide} {widest}");
        assert_eq!(width_with(10), narrow);
        list.show(&names, true, false);
        list.move_by(i32::MAX);

        // What the user chose stays while it is there, and only that.
        list.show(&names[..3], true, true);
        assert_eq!(list.selected(), name(0));
        list.show(&names[1..3], true, true);
        assert_eq!(list.selected(), name(1), "the first was not chosen by the user");
        list.move_by(1);
        list.show(&names[..3], false, true);
        assert_eq!(list.selected(), name(2));
        list.show(&names[..3], false, false);
        assert_eq!(list.selected(), None);
        list.move_by(1);
        assert_eq!(list.selected(), name(0));
        list.show(&names[..3], false, true);
        assert_eq!(list.selected(), name(0));
        list.show(&[], true, true);
        assert_eq!(list.selected(), None);
        window.destroy();
    }
}
