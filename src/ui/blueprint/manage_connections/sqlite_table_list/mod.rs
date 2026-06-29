//! Blueprint-backed SQLite table list widget for connection management.
//!
//! This widget renders precomputed SQLite table summary rows in a compact
//! table-like layout. It does not query SQLite itself; callers are responsible
//! for computing the rows and the optional physical size values before they are
//! passed in.

use std::cell::{Cell, RefCell};

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::ui::manage_connections::sqlite::{human_readable_file_size, human_readable_row_count};

mod imp {
    use super::*;

    /// Private GTK subclass backing the reusable SQLite table list widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/sqlite_table_list/sqlite_table_list.blp"
    )]
    pub struct AkhSqliteTableList {
        #[template_child]
        pub heading_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub error_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub empty_state_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub table_grid: TemplateChild<gtk::Grid>,
        pub rows: RefCell<Vec<SqliteTableListRowV1>>,
        pub total_table_count: Cell<usize>,
        pub show_size_column: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhSqliteTableList {
        const NAME: &'static str = "AkhSqliteTableList";
        type Type = super::AkhSqliteTableList;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhSqliteTableList {
        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhSqliteTableList {}
    impl BoxImpl for AkhSqliteTableList {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed SQLite table list widget.
    pub struct AkhSqliteTableList(ObjectSubclass<imp::AkhSqliteTableList>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// One precomputed SQLite table row displayed by [`AkhSqliteTableList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SqliteTableListRowV1 {
    /// User-visible table name.
    pub(crate) name: String,
    /// Exact row count for the sampled table.
    pub(crate) row_count: i64,
    /// Physical table size in bytes when available.
    pub(crate) table_size_bytes: Option<u64>,
}

impl From<&crate::ui::manage_connections::sqlite::SqliteTableSummary> for SqliteTableListRowV1 {
    /// Converts the shared SQLite summary model into a view model row.
    fn from(value: &crate::ui::manage_connections::sqlite::SqliteTableSummary) -> Self {
        Self {
            name: value.name.clone(),
            row_count: value.row_count,
            table_size_bytes: value.table_size_bytes,
        }
    }
}

impl AkhSqliteTableList {
    /// Creates a new SQLite table list widget with the supplied rows.
    pub(crate) fn new(rows: Vec<SqliteTableListRowV1>, total_table_count: usize) -> Self {
        let obj: AkhSqliteTableList = glib::Object::new();
        obj.set_rows(rows, total_table_count);
        obj
    }

    /// Replaces the displayed rows and rebuilds the table grid.
    pub(crate) fn set_rows(&self, rows: Vec<SqliteTableListRowV1>, total_table_count: usize) {
        let imp = self.imp();
        *imp.rows.borrow_mut() = rows;
        imp.total_table_count.set(total_table_count);
        imp.show_size_column.set(
            imp.rows
                .borrow()
                .iter()
                .any(|row| row.table_size_bytes.is_some()),
        );
        self.clear_error_message();
        self.rebuild_grid();
    }

    /// Shows an error state in place of the table rows.
    pub(crate) fn set_error_message(&self, message: Option<&str>) {
        if let Some(message) = message {
            let imp = self.imp();
            self.clear_grid_children();
            imp.table_grid.set_visible(false);
            imp.empty_state_label.set_visible(false);
            imp.error_label.set_text(message);
            imp.error_label.add_css_class("error");
            imp.error_label.set_visible(true);
            return;
        }

        self.clear_error_message();
    }

    /// Returns the heading label for tests.
    pub(crate) fn heading_label(&self) -> &gtk::Label {
        &self.imp().heading_label
    }

    /// Returns the error label for tests.
    pub(crate) fn error_label(&self) -> &gtk::Label {
        &self.imp().error_label
    }

    /// Returns the empty-state label for tests.
    pub(crate) fn empty_state_label(&self) -> &gtk::Label {
        &self.imp().empty_state_label
    }

    /// Returns the grid used to render the table rows for tests.
    pub(crate) fn table_grid(&self) -> &gtk::Grid {
        &self.imp().table_grid
    }

    /// Returns the currently displayed rows for tests.
    pub(crate) fn rows(&self) -> Vec<SqliteTableListRowV1> {
        self.imp().rows.borrow().clone()
    }

    /// Returns whether the table grid is showing the size column.
    pub(crate) fn shows_size_column(&self) -> bool {
        self.imp().show_size_column.get()
    }

    fn clear_error_message(&self) {
        let imp = self.imp();
        imp.error_label.set_text("");
        imp.error_label.remove_css_class("error");
        imp.error_label.set_visible(false);
    }

    fn rebuild_grid(&self) {
        let imp = self.imp();
        self.clear_grid_children();

        let rows = imp.rows.borrow();
        if rows.is_empty() {
            imp.table_grid.set_visible(false);
            imp.empty_state_label.set_text("No user tables.");
            imp.empty_state_label.set_visible(true);
            return;
        }

        imp.table_grid.set_visible(true);
        imp.empty_state_label.set_visible(false);

        let mut row_index: i32 = 0;
        self.attach_header_row(row_index);
        row_index += 1;

        let show_size_column = imp.show_size_column.get();
        for row in rows.iter() {
            self.attach_row(row_index, row, show_size_column);
            row_index += 1;
        }

        let remaining = imp.total_table_count.get().saturating_sub(rows.len());
        if remaining > 0 {
            let more_label = gtk::Label::new(Some(&format!("+ {remaining} more.")));
            more_label.set_xalign(0.0);
            more_label.set_halign(gtk::Align::Start);
            more_label.set_margin_top(4);
            let span = if show_size_column { 3 } else { 2 };
            imp.table_grid.attach(&more_label, 0, row_index, span, 1);
        }
    }

    fn attach_header_row(&self, row_index: i32) {
        let imp = self.imp();
        let header_table = self.build_header_label("Table", gtk::Align::Fill);
        let header_row_count = self.build_header_label("Row Count", gtk::Align::End);
        imp.table_grid.attach(&header_table, 0, row_index, 1, 1);
        imp.table_grid.attach(&header_row_count, 1, row_index, 1, 1);

        if imp.show_size_column.get() {
            let header_size = self.build_header_label("Size", gtk::Align::End);
            imp.table_grid.attach(&header_size, 2, row_index, 1, 1);
        }
    }

    fn attach_row(&self, row_index: i32, row: &SqliteTableListRowV1, show_size_column: bool) {
        let imp = self.imp();
        let table_name = self.build_data_label(&row.name, gtk::Align::Fill);
        let row_count =
            self.build_data_label(&human_readable_row_count(row.row_count), gtk::Align::End);

        imp.table_grid.attach(&table_name, 0, row_index, 1, 1);
        imp.table_grid.attach(&row_count, 1, row_index, 1, 1);

        if show_size_column {
            let size_text = row
                .table_size_bytes
                .map(human_readable_file_size)
                .unwrap_or_else(|| String::from("-"));
            let table_size = self.build_data_label(&size_text, gtk::Align::End);
            imp.table_grid.attach(&table_size, 2, row_index, 1, 1);
        }
    }

    fn build_header_label(&self, text: &str, align: gtk::Align) -> gtk::Label {
        let label = gtk::Label::new(Some(text));
        label.set_halign(align);
        label.set_xalign(match align {
            gtk::Align::End => 1.0,
            _ => 0.0,
        });
        label.add_css_class("heading");
        label
    }

    fn build_data_label(&self, text: &str, align: gtk::Align) -> gtk::Label {
        let label = gtk::Label::new(Some(text));
        label.set_halign(align);
        label.set_xalign(match align {
            gtk::Align::End => 1.0,
            _ => 0.0,
        });
        label.add_css_class("monospace");
        label
    }

    fn clear_grid_children(&self) {
        let imp = self.imp();
        while let Some(child) = imp.table_grid.first_child() {
            child.unparent();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rows_with_sizes() -> Vec<SqliteTableListRowV1> {
        vec![
            SqliteTableListRowV1 {
                name: String::from("alpha"),
                row_count: 12,
                table_size_bytes: Some(1024),
            },
            SqliteTableListRowV1 {
                name: String::from("beta_table"),
                row_count: 1_600_345,
                table_size_bytes: Some(5 * 1024 * 1024),
            },
        ]
    }

    fn sample_rows_without_sizes() -> Vec<SqliteTableListRowV1> {
        vec![
            SqliteTableListRowV1 {
                name: String::from("gamma"),
                row_count: 7,
                table_size_bytes: None,
            },
            SqliteTableListRowV1 {
                name: String::from("delta"),
                row_count: 404,
                table_size_bytes: None,
            },
        ]
    }

    fn grid_label_texts(grid: &gtk::Grid) -> Vec<String> {
        let mut texts = Vec::new();
        let mut child = grid.first_child();
        while let Some(widget) = child {
            if let Ok(label) = widget.clone().downcast::<gtk::Label>() {
                texts.push(label.text().to_string());
            }
            child = widget.next_sibling();
        }
        texts
    }

    #[gtk::test]
    fn constructs_sqlite_table_list_with_three_column_and_two_column_modes() {
        let with_sizes = AkhSqliteTableList::new(sample_rows_with_sizes(), 4);
        assert!(with_sizes.heading_label().text().as_str() == "Tables");
        assert!(with_sizes.shows_size_column());
        assert!(with_sizes.error_label().text().is_empty());
        assert!(
            grid_label_texts(with_sizes.table_grid()).contains(&String::from("Size")),
            "The table list should show a size header when rows include table size data."
        );
        assert!(
            grid_label_texts(with_sizes.table_grid()).contains(&String::from("alpha")),
            "The table list should include the first sample table."
        );
        assert!(
            grid_label_texts(with_sizes.table_grid()).contains(&String::from("1.0 KB")),
            "The table list should format the physical size for the first sample table."
        );
        assert!(
            grid_label_texts(with_sizes.table_grid()).contains(&String::from("5.0 MB")),
            "The table list should format the physical size for the second sample table."
        );
        assert!(
            grid_label_texts(with_sizes.table_grid()).contains(&String::from("+ 2 more.")),
            "The table list should show the remaining table count footer."
        );

        let without_sizes = AkhSqliteTableList::new(sample_rows_without_sizes(), 2);
        assert!(!without_sizes.shows_size_column());
        assert!(
            !grid_label_texts(without_sizes.table_grid()).contains(&String::from("Size")),
            "The table list should omit the size header when all rows omit physical sizes."
        );
        assert!(
            grid_label_texts(without_sizes.table_grid()).contains(&String::from("gamma")),
            "The table list should include the first row in the two-column layout."
        );
        assert!(
            grid_label_texts(without_sizes.table_grid()).contains(&String::from("404")),
            "The table list should show compact row counts in the two-column layout."
        );
    }
}
