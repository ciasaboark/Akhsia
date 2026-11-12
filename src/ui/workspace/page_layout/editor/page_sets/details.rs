use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

#[cfg(test)]
use crate::state::LengthUnitV1;
use crate::state::{
    LengthV1, PageDefinitionV1, PageOrientationV1, PageSetupV1, PageUnitSystemV1, PaperSizeV1,
};
use crate::ui::workspace::page_layout::common::layout_adapter::{PageSetSummary, page_size_points};
use crate::ui::workspace::page_layout::editor::page_sets::conversion_dialog::{
    show_page_size_conversion_warning, show_unit_system_conversion_warning,
};

/// How long typing in the name field must pause before the name is saved.
const NAME_SAVE_DELAY: std::time::Duration = std::time::Duration::from_millis(500);

/// Shows the editable page-set properties in the right sidebar.
#[derive(Clone)]
pub(crate) struct PageSetDetailsPanel {
    root: gtk::Box,
    content: gtk::Box,
    selected_page_set: Rc<RefCell<Option<PageSetSummary>>>,
    syncing: Rc<Cell<bool>>,
    on_change: Rc<dyn Fn(PageSetSummary)>,
    /// Pending save of a typed name; saving rebuilds the page set cards, so it waits for a pause.
    pending_name_save: Rc<RefCell<Option<gtk::glib::SourceId>>>,
    name_entry: gtk::Entry,
    page_size_combo: gtk::ComboBoxText,
    portrait_button: gtk::CheckButton,
    landscape_button: gtk::CheckButton,
    custom_width_entry: gtk::Entry,
    custom_height_entry: gtk::Entry,
    width_units_label: gtk::Label,
    height_units_label: gtk::Label,
    unit_system_combo: gtk::ComboBoxText,
    custom_size_row: gtk::Box,
    orientation_row: gtk::Box,
    margin_spins: [gtk::SpinButton; 4],
    delete_button: gtk::Button,
    edit_button: gtk::Button,
    template_button: gtk::Button,
}

impl PageSetDetailsPanel {
    /// Builds the right-side page-set editor panel.
    pub(crate) fn new(on_change: Rc<dyn Fn(PageSetSummary)>) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.add_css_class("page-layout-details");
        // Only as wide as the controls need; the card grid takes the remaining space.
        root.set_width_request(300);
        root.set_hexpand(false);
        root.set_vexpand(true);
        root.set_margin_top(12);
        root.set_margin_bottom(12);
        root.set_margin_end(12);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.set_hexpand(false);
        content.set_vexpand(true);

        let scroller = gtk::ScrolledWindow::new();
        scroller.set_hexpand(false);
        scroller.set_vexpand(true);
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_child(Some(&content));
        root.append(&scroller);

        let selected_page_set = Rc::new(RefCell::new(None));
        let syncing = Rc::new(Cell::new(false));

        let title = gtk::Label::new(Some("Page Set"));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        content.append(&title);

        let name_entry = gtk::Entry::new();
        let name_row = build_field_row("Name", &name_entry);
        content.append(&name_row);

        let page_size_combo = gtk::ComboBoxText::new();
        page_size_combo.set_hexpand(true);
        let page_size_row = build_field_row("Page Size", &page_size_combo);
        content.append(&page_size_row);

        let orientation_row = gtk::Box::new(gtk::Orientation::Vertical, 6);
        orientation_row.append(&field_label("Orientation"));
        let orientation_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        orientation_buttons.add_css_class("linked");
        let portrait_button = gtk::CheckButton::with_label("Portrait");
        let landscape_button = gtk::CheckButton::with_label("Landscape");
        landscape_button.set_group(Some(&portrait_button));
        portrait_button.set_active(true);
        orientation_buttons.append(&portrait_button);
        orientation_buttons.append(&landscape_button);
        orientation_row.append(&orientation_buttons);
        content.append(&orientation_row);

        let custom_size_row = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let width_row = gtk::Box::new(gtk::Orientation::Vertical, 6);
        width_row.append(&field_label("Width"));
        let width_input_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let custom_width_entry = gtk::Entry::new();
        custom_width_entry.set_hexpand(true);
        let width_units_label = gtk::Label::new(Some("in"));
        width_units_label.set_xalign(0.0);
        width_input_row.append(&custom_width_entry);
        width_input_row.append(&width_units_label);
        width_row.append(&width_input_row);

        let height_row = gtk::Box::new(gtk::Orientation::Vertical, 6);
        height_row.append(&field_label("Height"));
        let height_input_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let custom_height_entry = gtk::Entry::new();
        custom_height_entry.set_hexpand(true);
        let height_units_label = gtk::Label::new(Some("in"));
        height_units_label.set_xalign(0.0);
        height_input_row.append(&custom_height_entry);
        height_input_row.append(&height_units_label);
        height_row.append(&height_input_row);

        custom_size_row.append(&width_row);
        custom_size_row.append(&height_row);
        content.append(&custom_size_row);

        let unit_system_combo = gtk::ComboBoxText::new();
        unit_system_combo.append(Some("us"), PageUnitSystemV1::UsCustomary.label());
        unit_system_combo.append(Some("metric"), PageUnitSystemV1::Metric.label());
        let unit_system_row = build_field_row("Units", &unit_system_combo);
        content.append(&unit_system_row);

        // Margins in the display units, in top, right, bottom, left order.
        content.append(&field_label("Margins"));
        let margin_grid = gtk::Grid::new();
        margin_grid.set_row_spacing(6);
        margin_grid.set_column_spacing(8);
        let margin_spins: [gtk::SpinButton; 4] = std::array::from_fn(|_| {
            let spin = gtk::SpinButton::with_range(0.0, 500.0, 0.05);
            spin.set_digits(2);
            spin.set_hexpand(true);
            spin
        });
        for (index, name) in ["Top", "Right", "Bottom", "Left"].iter().enumerate() {
            let cell = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let label = gtk::Label::new(Some(name));
            label.set_xalign(0.0);
            label.add_css_class("dim-label");
            cell.append(&label);
            cell.append(&margin_spins[index]);
            margin_grid.attach(&cell, (index % 2) as i32, (index / 2) as i32, 1, 1);
        }
        content.append(&margin_grid);

        // Three full-width buttons: the page set's actions, from the common one to the destructive.
        let footer = gtk::Box::new(gtk::Orientation::Vertical, 8);
        footer.set_margin_top(4);
        let edit_button = gtk::Button::with_label("Edit Page Set");
        edit_button.add_css_class("suggested-action");
        let template_button = gtk::Button::with_label("Save As Template");
        template_button.set_tooltip_text(Some("Save this page set as a template you can reuse"));
        let delete_button = gtk::Button::with_label("Delete Page Set");
        delete_button.add_css_class("destructive-action");
        footer.append(&edit_button);
        footer.append(&template_button);
        footer.append(&delete_button);
        root.append(&footer);

        let panel = Self {
            root,
            content,
            selected_page_set,
            syncing,
            on_change,
            pending_name_save: Rc::new(RefCell::new(None)),
            name_entry,
            page_size_combo,
            portrait_button,
            landscape_button,
            custom_width_entry,
            custom_height_entry,
            width_units_label,
            height_units_label,
            unit_system_combo,
            custom_size_row,
            orientation_row,
            margin_spins,
            delete_button,
            edit_button,
            template_button,
        };
        panel.install_handlers();
        panel
    }

    /// Returns the panel root widget.
    pub(crate) fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }

    /// Returns true when a page set is currently shown in the panel.
    pub(crate) fn has_page_set(&self) -> bool {
        self.selected_page_set.borrow().is_some()
    }

    /// Returns the edit button used by the page-set details panel.
    pub(crate) fn edit_button(&self) -> gtk::Button {
        self.edit_button.clone()
    }

    /// Returns the delete button used by the page-set details panel.
    pub(crate) fn delete_button(&self) -> gtk::Button {
        self.delete_button.clone()
    }

    /// Returns the Save As Template button used by the page-set details panel.
    pub(crate) fn template_button(&self) -> gtk::Button {
        self.template_button.clone()
    }

    /// Replaces the displayed values with the selected page set's editable properties.
    pub(crate) fn set_page_set(&self, page_set: Option<&PageSetSummary>) {
        // A name still waiting to be saved belongs to the page set being left.
        self.save_pending_name();
        self.syncing.set(true);
        match page_set {
            Some(page_set) => {
                *self.selected_page_set.borrow_mut() = Some(page_set.clone());
                self.content.set_sensitive(true);

                self.name_entry.set_text(&page_set.name);
                self.unit_system_combo
                    .set_active_id(Some(match page_set.setup.unit_system {
                        PageUnitSystemV1::UsCustomary => "us",
                        PageUnitSystemV1::Metric => "metric",
                    }));

                self.refresh_page_size_options(page_set.setup.unit_system);
                let selected_page_size_id = page_size_combo_id(&page_set.setup.paper_size);
                self.page_size_combo
                    .set_active_id(Some(selected_page_size_id.as_str()));

                let is_custom = matches!(page_set.setup.paper_size, PaperSizeV1::Custom { .. });
                self.orientation_row.set_visible(!is_custom);
                self.custom_size_row.set_visible(is_custom);
                self.update_custom_units(page_set.setup.unit_system);

                self.portrait_button.set_active(matches!(
                    page_set.setup.orientation,
                    PageOrientationV1::Portrait
                ));
                self.landscape_button.set_active(matches!(
                    page_set.setup.orientation,
                    PageOrientationV1::Landscape
                ));

                let (width, height) = custom_page_size_values(&page_set.setup);
                self.custom_width_entry.set_text(&format_dimension(width));
                self.custom_height_entry.set_text(&format_dimension(height));
                let margins = &page_set.setup.margins;
                for (spin, length) in self
                    .margin_spins
                    .iter()
                    .zip([margins.top, margins.right, margins.bottom, margins.left])
                {
                    spin.set_value(convert_length_to_display(length, page_set.setup.unit_system));
                }
                self.delete_button.set_sensitive(true);
                self.edit_button.set_sensitive(true);
                self.template_button.set_sensitive(true);
            }
            None => {
                *self.selected_page_set.borrow_mut() = None;
                self.content.set_sensitive(false);
                self.name_entry.set_text("");
                self.page_size_combo.remove_all();
                self.orientation_row.set_visible(true);
                self.custom_size_row.set_visible(false);
                self.delete_button.set_sensitive(false);
                self.edit_button.set_sensitive(false);
                self.template_button.set_sensitive(false);
            }
        }
        self.syncing.set(false);
    }

    /// Saves the typed name now if its save is still waiting.
    fn save_pending_name(&self) {
        let pending = self.pending_name_save.borrow_mut().take();
        if let Some(pending) = pending {
            pending.remove();
            self.save_name();
        }
    }

    /// Stores the name in the entry on the selected page set.
    fn save_name(&self) {
        let name = self.name_entry.text().to_string();
        update_selected_page_set(
            &self.selected_page_set,
            "page set name change",
            &self.on_change,
            |page_set| {
                page_set.name = name;
                page_set.page.name = page_set.name.clone();
            },
        );
    }

    /// Installs the widget signal handlers used to keep the selected page set in sync.
    fn install_handlers(&self) {
        for (side, spin) in self.margin_spins.iter().enumerate() {
            let selected_page_set = self.selected_page_set.clone();
            let on_change = self.on_change.clone();
            let syncing = self.syncing.clone();
            spin.connect_value_changed(move |spin| {
                if syncing.get() {
                    return;
                }
                let value = spin.value();
                update_selected_page_set(&selected_page_set, "page margin change", &on_change, |page_set| {
                    let length = length_from_display(value, page_set.setup.unit_system);
                    let margins = &mut page_set.setup.margins;
                    match side {
                        0 => margins.top = length,
                        1 => margins.right = length,
                        2 => margins.bottom = length,
                        _ => margins.left = length,
                    }
                });
            });
        }

        // Saving rebuilds every page set card, so typing only schedules the save.
        self.name_entry.connect_changed({
            let panel = self.clone();
            move |_| {
                if panel.syncing.get() {
                    return;
                }
                if let Some(pending) = panel.pending_name_save.borrow_mut().take() {
                    pending.remove();
                }
                let saver = panel.clone();
                let id = gtk::glib::timeout_add_local_once(NAME_SAVE_DELAY, move || {
                    saver.pending_name_save.borrow_mut().take();
                    saver.save_name();
                });
                *panel.pending_name_save.borrow_mut() = Some(id);
            }
        });

        self.page_size_combo.connect_changed({
            let panel = self.clone();
            move |combo| {
                if panel.syncing.get() {
                    return;
                }
                let Some(active_id) = combo.active_id() else {
                    return;
                };
                if active_id.as_str().starts_with("header:") {
                    panel.sync_from_current_page_set();
                    return;
                }
                panel.apply_page_size_selection(active_id.as_str());
            }
        });

        self.portrait_button.connect_toggled({
            let selected_page_set = self.selected_page_set.clone();
            let on_change = self.on_change.clone();
            let syncing = self.syncing.clone();
            move |button| {
                if syncing.get() || !button.is_active() {
                    return;
                }
                update_selected_page_set(
                    &selected_page_set,
                    "page orientation change",
                    &on_change,
                    |page_set| {
                        page_set.setup.orientation = PageOrientationV1::Portrait;
                        sync_page_geometry(page_set);
                    },
                );
            }
        });

        self.landscape_button.connect_toggled({
            let selected_page_set = self.selected_page_set.clone();
            let on_change = self.on_change.clone();
            let syncing = self.syncing.clone();
            move |button| {
                if syncing.get() || !button.is_active() {
                    return;
                }
                update_selected_page_set(
                    &selected_page_set,
                    "page orientation change",
                    &on_change,
                    |page_set| {
                        page_set.setup.orientation = PageOrientationV1::Landscape;
                        sync_page_geometry(page_set);
                    },
                );
            }
        });

        self.custom_width_entry.connect_changed({
            let selected_page_set = self.selected_page_set.clone();
            let on_change = self.on_change.clone();
            let syncing = self.syncing.clone();
            move |entry| {
                if syncing.get() {
                    return;
                }
                let Ok(width) = entry.text().as_str().trim().parse::<f64>() else {
                    return;
                };
                update_selected_page_set(
                    &selected_page_set,
                    "custom page width change",
                    &on_change,
                    |page_set| {
                        let unit_system = page_set.setup.unit_system;
                        let height = custom_page_size_values(&page_set.setup).1;
                        page_set.setup.paper_size = PaperSizeV1::Custom {
                            width: length_from_display(width, unit_system),
                            height: length_from_display(height, unit_system),
                        };
                        sync_page_geometry(page_set);
                    },
                );
            }
        });

        self.custom_height_entry.connect_changed({
            let selected_page_set = self.selected_page_set.clone();
            let on_change = self.on_change.clone();
            let syncing = self.syncing.clone();
            move |entry| {
                if syncing.get() {
                    return;
                }
                let Ok(height) = entry.text().as_str().trim().parse::<f64>() else {
                    return;
                };
                update_selected_page_set(
                    &selected_page_set,
                    "custom page height change",
                    &on_change,
                    |page_set| {
                        let unit_system = page_set.setup.unit_system;
                        let width = custom_page_size_values(&page_set.setup).0;
                        page_set.setup.paper_size = PaperSizeV1::Custom {
                            width: length_from_display(width, unit_system),
                            height: length_from_display(height, unit_system),
                        };
                        sync_page_geometry(page_set);
                    },
                );
            }
        });

        self.unit_system_combo.connect_changed({
            let panel = self.clone();
            move |combo| {
                if panel.syncing.get() {
                    return;
                }
                let Some(active_id) = combo.active_id() else {
                    return;
                };
                let Some(new_unit_system) = unit_system_from_combo_id(active_id.as_str()) else {
                    return;
                };
                panel.apply_unit_system_selection(new_unit_system);
            }
        });
    }

    /// Applies a standard page size or custom page size selection.
    fn apply_page_size_selection(&self, active_id: &str) {
        let Some(page_size) = page_size_from_combo_id(active_id) else {
            return;
        };
        if matches!(page_size, PaperSizeV1::Custom { .. }) {
            update_selected_page_set(
                &self.selected_page_set,
                "page size change",
                &self.on_change,
                |page_set| {
                    let unit_system = page_set.setup.unit_system;
                    let (width, height) = page_size_points(&page_set.setup, &page_set.page);
                    page_set.setup.paper_size = PaperSizeV1::Custom {
                        width: length_from_display(
                            convert_length_to_display(LengthV1::points(width), unit_system),
                            unit_system,
                        ),
                        height: length_from_display(
                            convert_length_to_display(LengthV1::points(height), unit_system),
                            unit_system,
                        ),
                    };
                    sync_page_geometry(page_set);
                },
            );
            self.sync_from_current_page_set();
            return;
        }

        let Some(page_set) = self.selected_page_set.borrow().clone() else {
            return;
        };
        let current_unit_system = page_set.setup.unit_system;
        let new_unit_system = page_size.unit_system();
        let new_page_size_label = page_size.label();
        let page_size_for_convert = page_size.clone();
        let page_size_for_keep = page_size.clone();

        if current_unit_system != new_unit_system {
            show_page_size_conversion_warning(
                &self.root,
                current_unit_system.label(),
                &new_page_size_label,
                new_unit_system.label(),
                {
                    let panel = self.clone();
                    move || {
                        let page_size_for_convert = page_size_for_convert.clone();
                        update_selected_page_set(
                            &panel.selected_page_set,
                            "page size conversion",
                            &panel.on_change,
                            move |page_set| {
                                page_set.setup.unit_system = new_unit_system;
                                page_set.setup.paper_size = page_size_for_convert.clone();
                                convert_page_setup_measurements(
                                    &mut page_set.setup,
                                    current_unit_system,
                                    new_unit_system,
                                );
                                sync_page_geometry(page_set);
                            },
                        );
                        panel.sync_from_current_page_set();
                    }
                },
                {
                    let panel = self.clone();
                    move || {
                        let page_size_for_keep = page_size_for_keep.clone();
                        update_selected_page_set(
                            &panel.selected_page_set,
                            "page size keep current",
                            &panel.on_change,
                            move |page_set| {
                                page_set.setup.paper_size = page_size_for_keep.clone();
                                sync_page_geometry(page_set);
                            },
                        );
                        panel.sync_from_current_page_set();
                    }
                },
            );
            return;
        }

        update_selected_page_set(
            &self.selected_page_set,
            "page size change",
            &self.on_change,
            move |page_set| {
                page_set.setup.paper_size = page_size.clone();
                sync_page_geometry(page_set);
            },
        );
        self.sync_from_current_page_set();
    }

    /// Applies a unit-system selection, showing the conversion warning when needed.
    fn apply_unit_system_selection(&self, new_unit_system: PageUnitSystemV1) {
        let Some(page_set) = self.selected_page_set.borrow().clone() else {
            return;
        };
        if page_set.setup.unit_system == new_unit_system {
            return;
        }

        let page_size_label = page_set.setup.paper_size.label();
        let current_unit_label = page_set.setup.unit_system.label();
        let new_unit_label = new_unit_system.label();

        show_unit_system_conversion_warning(
            &self.root,
            &page_size_label,
            current_unit_label,
            new_unit_label,
            {
                let panel = self.clone();
                move || {
                    update_selected_page_set(
                        &panel.selected_page_set,
                        "unit system conversion",
                        &panel.on_change,
                        move |page_set| {
                            let old_unit_system = page_set.setup.unit_system;
                            page_set.setup.unit_system = new_unit_system;
                            convert_page_setup_measurements(
                                &mut page_set.setup,
                                old_unit_system,
                                new_unit_system,
                            );
                            sync_page_geometry(page_set);
                        },
                    );
                    panel.sync_from_current_page_set();
                }
            },
            {
                let panel = self.clone();
                move || {
                    panel.sync_from_current_page_set();
                }
            },
        );
    }

    /// Refreshes the page-size dropdown choices for the supplied unit system.
    fn refresh_page_size_options(&self, unit_system: PageUnitSystemV1) {
        self.page_size_combo.remove_all();
        for (id, label) in page_size_combo_entries(unit_system) {
            self.page_size_combo.append(Some(id.as_str()), &label);
        }
    }

    /// Synchronizes the controls from the current selected page set.
    fn sync_from_current_page_set(&self) {
        let current = self.selected_page_set.borrow().clone();
        self.set_page_set(current.as_ref());
    }

    /// Updates the units label for custom page dimensions.
    fn update_custom_units(&self, unit_system: PageUnitSystemV1) {
        let label = match unit_system {
            PageUnitSystemV1::Metric => "mm",
            PageUnitSystemV1::UsCustomary => "in",
        };
        self.width_units_label.set_label(label);
        self.height_units_label.set_label(label);
    }
}

/// Converts a selected page-set update into the saved summary and emits it to the browser.
fn update_selected_page_set<F>(
    selected_page_set: &Rc<RefCell<Option<PageSetSummary>>>,
    change_label: &str,
    on_change: &Rc<dyn Fn(PageSetSummary)>,
    update: F,
) where
    F: FnOnce(&mut PageSetSummary),
{
    let Ok(mut selected_page_set) = selected_page_set.try_borrow_mut() else {
        log::error!(
            "page set {change_label} was not recorded: page set state was already borrowed"
        );
        return;
    };
    let Some(page_set) = selected_page_set.as_mut() else {
        return;
    };
    update(page_set);
    let updated_page_set = page_set.clone();
    drop(selected_page_set);
    on_change(updated_page_set);
}

/// Applies a page set's geometry to the derived preview page definition.
fn sync_page_geometry(page_set: &mut PageSetSummary) {
    let (width, height) = page_size_points(&page_set.setup, &page_set.page);
    page_set.page.width = width;
    page_set.page.height = height;
}

/// Converts all layout-sensitive page setup values between unit systems.
fn convert_page_setup_measurements(
    setup: &mut PageSetupV1,
    old_unit_system: PageUnitSystemV1,
    new_unit_system: PageUnitSystemV1,
) {
    if old_unit_system == new_unit_system {
        return;
    }
    setup.margins = convert_insets(setup.margins, old_unit_system, new_unit_system);
    if let PaperSizeV1::Custom { width, height } = &mut setup.paper_size {
        *width = convert_length(*width, old_unit_system, new_unit_system);
        *height = convert_length(*height, old_unit_system, new_unit_system);
    }
}

/// Converts a set of insets to a new measurement system.
fn convert_insets(
    insets: crate::state::InsetsV1,
    old_unit_system: PageUnitSystemV1,
    new_unit_system: PageUnitSystemV1,
) -> crate::state::InsetsV1 {
    crate::state::InsetsV1 {
        top: convert_length(insets.top, old_unit_system, new_unit_system),
        right: convert_length(insets.right, old_unit_system, new_unit_system),
        bottom: convert_length(insets.bottom, old_unit_system, new_unit_system),
        left: convert_length(insets.left, old_unit_system, new_unit_system),
    }
}

/// Converts one saved length between the two page measurement systems.
fn convert_length(
    length: LengthV1,
    old_unit_system: PageUnitSystemV1,
    new_unit_system: PageUnitSystemV1,
) -> LengthV1 {
    let points = crate::state::length_to_points(length);
    match new_unit_system {
        PageUnitSystemV1::Metric => {
            let value = if old_unit_system == PageUnitSystemV1::Metric {
                length.value
            } else {
                points * 25.4 / 72.0
            };
            LengthV1::millimeters(value)
        }
        PageUnitSystemV1::UsCustomary => {
            let value = if old_unit_system == PageUnitSystemV1::UsCustomary {
                length.value
            } else {
                points / 72.0
            };
            LengthV1::inches(value)
        }
    }
}

/// Returns the two display lengths for one page setup's custom dimensions.
fn custom_page_size_values(setup: &PageSetupV1) -> (f64, f64) {
    match &setup.paper_size {
        PaperSizeV1::Custom { width, height } => (
            convert_length_to_display(*width, setup.unit_system),
            convert_length_to_display(*height, setup.unit_system),
        ),
        _ => page_size_points(setup, &PageDefinitionV1::default()),
    }
}

/// Converts one saved length to the active display unit system.
fn convert_length_to_display(length: LengthV1, unit_system: PageUnitSystemV1) -> f64 {
    match unit_system {
        PageUnitSystemV1::Metric => crate::state::length_to_points(length) * 25.4 / 72.0,
        PageUnitSystemV1::UsCustomary => crate::state::length_to_points(length) / 72.0,
    }
}

/// Converts a value from the active display units into a saved length.
fn length_from_display(value: f64, unit_system: PageUnitSystemV1) -> LengthV1 {
    match unit_system {
        PageUnitSystemV1::Metric => LengthV1::millimeters(value),
        PageUnitSystemV1::UsCustomary => LengthV1::inches(value),
    }
}

/// Returns the label for one paper size entry inside the dropdown.
fn paper_size_display_label(size: PaperSizeV1) -> String {
    match size {
        PaperSizeV1::Letter => "Letter (8.50 in x 11.00 in)".to_string(),
        PaperSizeV1::Legal => "Legal (8.50 in x 14.00 in)".to_string(),
        PaperSizeV1::Tabloid => "Tabloid / Ledger (11.00 in x 17.00 in)".to_string(),
        PaperSizeV1::Executive => "Executive (7.25 in x 10.50 in)".to_string(),
        PaperSizeV1::Statement => "Statement (5.50 in x 8.50 in)".to_string(),
        PaperSizeV1::A3 => "A3 (297 mm x 420 mm)".to_string(),
        PaperSizeV1::B4 => "B4 (250 mm x 353 mm)".to_string(),
        PaperSizeV1::B5 => "B5 (176 mm x 250 mm)".to_string(),
        PaperSizeV1::A4 => "A4 (210 mm x 297 mm)".to_string(),
        PaperSizeV1::A5 => "A5 (148 mm x 210 mm)".to_string(),
        PaperSizeV1::A6 => "A6 (105 mm x 148 mm)".to_string(),
        PaperSizeV1::Custom { .. } => "Custom".to_string(),
    }
}

/// Returns the identifier used to store a paper size choice in the dropdown.
fn page_size_combo_id(size: &PaperSizeV1) -> String {
    match size {
        PaperSizeV1::Letter => "paper:letter".to_string(),
        PaperSizeV1::Legal => "paper:legal".to_string(),
        PaperSizeV1::Tabloid => "paper:tabloid".to_string(),
        PaperSizeV1::Executive => "paper:executive".to_string(),
        PaperSizeV1::Statement => "paper:statement".to_string(),
        PaperSizeV1::A3 => "paper:a3".to_string(),
        PaperSizeV1::B4 => "paper:b4".to_string(),
        PaperSizeV1::B5 => "paper:b5".to_string(),
        PaperSizeV1::A4 => "paper:a4".to_string(),
        PaperSizeV1::A5 => "paper:a5".to_string(),
        PaperSizeV1::A6 => "paper:a6".to_string(),
        PaperSizeV1::Custom { .. } => "custom".to_string(),
    }
}

/// Converts one dropdown identifier back into a paper size.
fn page_size_from_combo_id(id: &str) -> Option<PaperSizeV1> {
    match id {
        "custom" => Some(PaperSizeV1::Custom {
            width: LengthV1::inches(8.5),
            height: LengthV1::inches(11.0),
        }),
        "paper:letter" => Some(PaperSizeV1::Letter),
        "paper:legal" => Some(PaperSizeV1::Legal),
        "paper:tabloid" => Some(PaperSizeV1::Tabloid),
        "paper:executive" => Some(PaperSizeV1::Executive),
        "paper:statement" => Some(PaperSizeV1::Statement),
        "paper:a3" => Some(PaperSizeV1::A3),
        "paper:b4" => Some(PaperSizeV1::B4),
        "paper:b5" => Some(PaperSizeV1::B5),
        "paper:a4" => Some(PaperSizeV1::A4),
        "paper:a5" => Some(PaperSizeV1::A5),
        "paper:a6" => Some(PaperSizeV1::A6),
        _ => None,
    }
}

/// Converts one dropdown identifier back into a unit system.
fn unit_system_from_combo_id(id: &str) -> Option<PageUnitSystemV1> {
    match id {
        "us" => Some(PageUnitSystemV1::UsCustomary),
        "metric" => Some(PageUnitSystemV1::Metric),
        _ => None,
    }
}

/// Builds one field row with a caption and a control widget.
fn build_field_row(title: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 6);
    row.append(&field_label(title));
    row.append(control);
    row
}

/// Builds a caption label used by form-style sidebar rows.
fn field_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("caption");
    label
}

/// The named sizes of each system, smallest first.
const US_PAPER_SIZES: &[PaperSizeV1] = &[
    PaperSizeV1::Statement,
    PaperSizeV1::Executive,
    PaperSizeV1::Letter,
    PaperSizeV1::Legal,
    PaperSizeV1::Tabloid,
];
const METRIC_PAPER_SIZES: &[PaperSizeV1] =
    &[PaperSizeV1::A6, PaperSizeV1::A5, PaperSizeV1::B5, PaperSizeV1::A4, PaperSizeV1::B4, PaperSizeV1::A3];

/// Returns the page-size combo entries for one unit system in display order.
fn page_size_combo_entries(unit_system: PageUnitSystemV1) -> Vec<(String, String)> {
    let mut entries = vec![("custom".to_string(), "Custom".to_string())];

    let (first_group_label, first_group_sizes, second_group_label, second_group_sizes) =
        match unit_system {
            PageUnitSystemV1::Metric => ("Metric", METRIC_PAPER_SIZES, "US Customary System", US_PAPER_SIZES),
            PageUnitSystemV1::UsCustomary => ("US Customary System", US_PAPER_SIZES, "Metric", METRIC_PAPER_SIZES),
        };

    entries.push((
        format!(
            "header:{}",
            first_group_label.to_ascii_lowercase().replace(' ', "-")
        ),
        first_group_label.to_string(),
    ));
    entries.extend(first_group_sizes.into_iter().map(|size| {
        let id = page_size_combo_id(&size);
        (id, format!("  {}", paper_size_display_label(size.clone())))
    }));
    entries.push((
        format!(
            "header:{}",
            second_group_label.to_ascii_lowercase().replace(' ', "-")
        ),
        second_group_label.to_string(),
    ));
    entries.extend(second_group_sizes.into_iter().map(|size| {
        let id = page_size_combo_id(&size);
        (id, format!("  {}", paper_size_display_label(size.clone())))
    }));

    entries
}

/// Formats a page dimension for display in the custom-size text entries.
fn format_dimension(value: f64) -> String {
    if (value - value.round()).abs() < 0.005 {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirms that the page-size dropdown keeps the custom option first in US customary mode.
    #[test]
    fn page_size_combo_entries_start_with_custom_and_group_us_sizes_first_for_us_units() {
        let entries = page_size_combo_entries(PageUnitSystemV1::UsCustomary);
        assert_eq!(entries.first().map(|(id, _)| id.as_str()), Some("custom"));
        assert_eq!(entries[1].0.as_str(), "header:us-customary-system");
        // Each group runs from the smallest size to the largest.
        let ids: Vec<&str> = entries.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(
            &ids[2..8],
            ["paper:statement", "paper:executive", "paper:letter", "paper:legal", "paper:tabloid", "header:metric"]
        );
        assert_eq!(
            &ids[8..],
            ["paper:a6", "paper:a5", "paper:b5", "paper:a4", "paper:b4", "paper:a3"]
        );
    }

    /// Confirms that unit conversion helpers preserve the physical size across systems.
    #[test]
    fn convert_length_switches_between_inches_and_millimeters() {
        let inch = LengthV1::inches(1.0);
        let mm = convert_length(
            inch,
            PageUnitSystemV1::UsCustomary,
            PageUnitSystemV1::Metric,
        );
        assert!((mm.value - 25.4).abs() < 0.01);
        assert_eq!(mm.unit, LengthUnitV1::Mm);

        let back = convert_length(mm, PageUnitSystemV1::Metric, PageUnitSystemV1::UsCustomary);
        assert!((back.value - 1.0).abs() < 0.01);
        assert_eq!(back.unit, LengthUnitV1::In);
    }
}
