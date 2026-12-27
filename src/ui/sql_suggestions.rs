//! The list of suggestions of the SQL editor. It can hold thousands of names, of which only the rows in view are drawn.

use relm4::gtk::{self, pango, prelude::*};

/// How many rows are in view. The others are reached by scrolling.
const ROWS: u32 = 12;
/// How wide the list gets at most, without the space beside the names. Longer ones are cut in the middle.
const MOST_WIDTH: i32 = 560;
/// The space beside and above a name.
const MARGINS: (i32, i32) = (10, 6);

#[derive(Clone)]
pub(super) struct Suggestions {
    pub(super) root: gtk::ScrolledWindow,
    view: gtk::ListView,
    names: gtk::StringList,
    selection: gtk::SingleSelection,
}

impl Suggestions {
    /// `choose` gets the name that is clicked.
    pub(super) fn new(choose: impl Fn(&str) + Clone + 'static) -> Self {
        let names = gtk::StringList::new(&[]);
        let selection = gtk::SingleSelection::new(Some(names.clone()));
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
                if let Some(name) = clicked.upgrade().and_then(|item| name_of(&item.item()?)) {
                    choose(&name);
                }
            });
            row.add_controller(click);
            item.set_child(Some(&row));
        });
        factory.connect_bind(|_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
            let label = item.child().and_then(|row| row.first_child()).and_downcast::<gtk::Label>();
            if let (Some(label), Some(name)) = (label, item.item().and_then(|name| name_of(&name))) {
                label.set_label(&name);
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
        Self { root, view, names, selection }
    }

    /// Shows `names` with the one at `selected` chosen.
    pub(super) fn show(&self, names: &[String], selected: usize) {
        let texts: Vec<&str> = names.iter().map(String::as_str).collect();
        self.names.splice(0, self.names.n_items(), &texts);
        let longest = texts.iter().max_by_key(|name| name.chars().count()).copied().unwrap_or_default();
        let (width, height) = self.view.create_pango_layout(Some(longest)).pixel_size();
        // Always the width of the longest name, and not of those in view, so that it stays the same while scrolling.
        self.root.set_min_content_width(width.min(MOST_WIDTH) + 2 * MARGINS.0 + 4);
        let row = self.view.first_child().map_or(0, |row| row.measure(gtk::Orientation::Vertical, -1).1).max(height + 2 * MARGINS.1);
        self.root.set_max_content_height(row * ROWS as i32);
        // A scroll bar has a height of its own, which is more than that of a single row.
        let scrolls = self.names.n_items() > ROWS;
        self.root.set_vscrollbar_policy(if scrolls { gtk::PolicyType::Automatic } else { gtk::PolicyType::Never });
        self.select(selected as u32);
    }

    /// The name that is chosen, and its position.
    pub(super) fn selected(&self) -> Option<(usize, String)> {
        let name = self.selection.selected_item().and_then(|name| name_of(&name))?;
        Some((self.selection.selected() as usize, name))
    }

    /// Chooses the name that is `rows` further down, or up when negative, and brings it into view.
    pub(super) fn move_by(&self, rows: i32) {
        if self.names.n_items() > 0 {
            self.select(self.selection.selected().saturating_add_signed(rows).min(self.names.n_items() - 1));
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

fn name_of(item: &gtk::glib::Object) -> Option<String> {
    item.downcast_ref::<gtk::StringObject>().map(|name| name.string().to_string())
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

        let names: Vec<String> = (0..5000).map(|number| format!("table_{number}")).collect();
        list.show(&names, 0);
        let at = |list: &Suggestions| list.selected().map(|(position, _)| position);
        assert_eq!(list.selected(), Some((0, String::from("table_0"))));
        list.move_by(-1);
        assert_eq!(at(&list), Some(0));
        list.move_page(1);
        assert_eq!(at(&list), Some(11));
        list.move_by(i32::MAX);
        assert_eq!(list.selected(), Some((4999, String::from("table_4999"))));
        list.move_by(1);
        assert_eq!(at(&list), Some(4999));
        let drawn = std::iter::successors(list.view.first_child(), |row| row.next_sibling()).count();
        assert!(drawn < 1000, "{drawn} rows");

        list.show(&names[..3], 2);
        assert_eq!(at(&list), Some(2));
        list.show(&[], 0);
        assert_eq!(list.selected(), None);
        window.destroy();
    }
}
