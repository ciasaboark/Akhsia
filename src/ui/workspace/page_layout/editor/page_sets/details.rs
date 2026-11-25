use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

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

/// Shows the editable page-set properties in a side panel that runs the full height of the view.
///
/// The properties are libadwaita rows in two cards, Page Set and Margins, above the page set's
/// action buttons.
#[derive(Clone)]
pub(crate) struct PageSetDetailsPanel {
    root: gtk::Box,
    content: gtk::Box,
    selected_page_set: Rc<RefCell<Option<PageSetSummary>>>,
    syncing: Rc<Cell<bool>>,
    on_change: Rc<dyn Fn(PageSetSummary)>,
    /// Pending save of a typed name; saving rebuilds the page set cards, so it waits for a pause.
    pending_name_save: Rc<RefCell<Option<gtk::glib::SourceId>>>,
    name_entry: adw::EntryRow,
    page_size_combo: adw::ComboRow,
    /// The identifier of each entry in the page size list, in list order.
    page_size_ids: Rc<RefCell<Vec<String>>>,
    orientation_row: adw::ActionRow,
    orientation_toggles: adw::ToggleGroup,
    custom_width_row: adw::SpinRow,
    custom_height_row: adw::SpinRow,
    unit_system_combo: adw::ComboRow,
    margins_group: adw::PreferencesGroup,
    margin_spins: [adw::SpinRow; 4],
    footer: gtk::Box,
    delete_button: gtk::Button,
    edit_button: gtk::Button,
    template_button: gtk::Button,
}

impl PageSetDetailsPanel {
    /// Builds the right-side page-set editor panel.
    pub(crate) fn new(on_change: Rc<dyn Fn(PageSetSummary)>) -> Self {
        // A true side panel: it fills the height of the view and has no card or margin around it.
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("page-layout-side-panel");
        root.set_width_request(320);
        root.set_hexpand(false);
        root.set_vexpand(true);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        content.set_hexpand(false);
        content.set_vexpand(true);
        content.set_margin_top(12);
        content.set_margin_bottom(12);
        content.set_margin_start(12);
        content.set_margin_end(12);

        let scroller = gtk::ScrolledWindow::new();
        scroller.set_hexpand(false);
        scroller.set_vexpand(true);
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_child(Some(&content));
        root.append(&scroller);

        let selected_page_set = Rc::new(RefCell::new(None));
        let syncing = Rc::new(Cell::new(false));

        let page_group = adw::PreferencesGroup::builder().title("Page Set").build();

        let name_entry = adw::EntryRow::builder().title("Name").build();
        page_group.add(&name_entry);

        let page_size_combo = adw::ComboRow::builder().title("Page Size").build();
        crate::ui::workspace::page_layout::editor::panel_rows::limit_popup_width(&page_size_combo, 35);
        page_group.add(&page_size_combo);

        let orientation_row = adw::ActionRow::builder().title("Orientation").build();
        let orientation_toggles = adw::ToggleGroup::new();
        orientation_toggles.add(adw::Toggle::builder().name("portrait").label("Portrait").build());
        orientation_toggles.add(adw::Toggle::builder().name("landscape").label("Landscape").build());
        orientation_toggles.set_active_name(Some("portrait"));
        orientation_toggles.set_valign(gtk::Align::Center);
        orientation_row.add_suffix(&orientation_toggles);
        page_group.add(&orientation_row);

        let dimension_row = |title: &str| {
            adw::SpinRow::builder()
                .title(title)
                .adjustment(&gtk::Adjustment::new(0.0, 0.0, 10_000.0, 0.1, 1.0, 0.0))
                .digits(2)
                .build()
        };
        let custom_width_row = dimension_row("Width");
        let custom_height_row = dimension_row("Height");
        page_group.add(&custom_width_row);
        page_group.add(&custom_height_row);

        let unit_system_combo = adw::ComboRow::builder()
            .title("Units")
            .model(&gtk::StringList::new(&[
                PageUnitSystemV1::UsCustomary.label(),
                PageUnitSystemV1::Metric.label(),
            ]))
            .build();
        page_group.add(&unit_system_combo);
        content.append(&page_group);

        // Margins in the display units, in top, right, bottom, left order.
        let margins_group = adw::PreferencesGroup::builder().title("Margins").build();
        let margin_spins: [adw::SpinRow; 4] = std::array::from_fn(|index| {
            let row = adw::SpinRow::builder()
                .title(["Top", "Right", "Bottom", "Left"][index])
                .adjustment(&gtk::Adjustment::new(0.0, 0.0, 500.0, 0.05, 0.25, 0.0))
                .digits(2)
                .build();
            margins_group.add(&row);
            row
        });
        content.append(&margins_group);

        // Three full-width buttons: the page set's actions, from the common one to the destructive.
        let footer = gtk::Box::new(gtk::Orientation::Vertical, 8);
        footer.set_margin_top(12);
        footer.set_margin_bottom(12);
        footer.set_margin_start(12);
        footer.set_margin_end(12);
        let edit_button = gtk::Button::with_label("Edit Page Set");
        edit_button.add_css_class("suggested-action");
        let template_button = gtk::Button::with_label("Save As Template");
        template_button.set_tooltip_text(Some("Save this page set as a template you can reuse"));
        let delete_button = gtk::Button::with_label("Delete Page Set");
        delete_button.add_css_class("destructive-action");
        footer.append(&edit_button);
        footer.append(&template_button);
        footer.append(&delete_button);
        let footer_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        footer_box.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        footer_box.append(&footer);
        root.append(&footer_box);
        let footer = footer_box;

        let panel = Self {
            root,
            content,
            selected_page_set,
            syncing,
            on_change,
            pending_name_save: Rc::new(RefCell::new(None)),
            name_entry,
            page_size_combo,
            page_size_ids: Rc::new(RefCell::new(Vec::new())),
            orientation_row,
            orientation_toggles,
            custom_width_row,
            custom_height_row,
            unit_system_combo,
            margins_group,
            margin_spins,
            footer,
            delete_button,
            edit_button,
            template_button,
        };
        panel.install_handlers();
        panel
    }

    /// Shows only the page's size, orientation, units and margins: the name and the page set's
    /// action buttons are left out, for a panel that edits a template's page layout.
    pub(crate) fn show_page_layout_only(&self) {
        self.name_entry.set_visible(false);
        self.footer.set_visible(false);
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
                self.unit_system_combo.set_selected(match page_set.setup.unit_system {
                    PageUnitSystemV1::UsCustomary => 0,
                    PageUnitSystemV1::Metric => 1,
                });

                self.refresh_page_size_options(page_set.setup.unit_system);
                let selected_page_size_id = page_size_combo_id(&page_set.setup.paper_size);
                let selected_index = self
                    .page_size_ids
                    .borrow()
                    .iter()
                    .position(|id| *id == selected_page_size_id);
                if let Some(index) = selected_index {
                    self.page_size_combo.set_selected(index as u32);
                }

                let is_custom = matches!(page_set.setup.paper_size, PaperSizeV1::Custom { .. });
                self.orientation_row.set_visible(!is_custom);
                self.custom_width_row.set_visible(is_custom);
                self.custom_height_row.set_visible(is_custom);
                self.update_unit_labels(page_set.setup.unit_system);

                self.orientation_toggles.set_active_name(Some(match page_set.setup.orientation {
                    PageOrientationV1::Portrait => "portrait",
                    PageOrientationV1::Landscape => "landscape",
                }));

                let (width, height) = custom_page_size_values(&page_set.setup);
                self.custom_width_row.set_value(width);
                self.custom_height_row.set_value(height);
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
                self.page_size_ids.borrow_mut().clear();
                self.page_size_combo.set_model(Some(&gtk::StringList::new(&[])));
                self.orientation_row.set_visible(true);
                self.custom_width_row.set_visible(false);
                self.custom_height_row.set_visible(false);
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
            spin.connect_value_notify(move |spin| {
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

        self.page_size_combo.connect_selected_notify({
            let panel = self.clone();
            move |combo| {
                if panel.syncing.get() {
                    return;
                }
                let active_id = panel.page_size_ids.borrow().get(combo.selected() as usize).cloned();
                let current_id = panel
                    .selected_page_set
                    .borrow()
                    .as_ref()
                    .map(|page_set| page_size_combo_id(&page_set.setup.paper_size));
                // Replacing the list resets its selection and reports it later, after the panel
                // has finished syncing. A choice the page set already has is not a change.
                if let Some(active_id) = active_id.filter(|id| Some(id) != current_id.as_ref()) {
                    panel.apply_page_size_selection(&active_id);
                }
            }
        });

        self.orientation_toggles.connect_active_name_notify({
            let selected_page_set = self.selected_page_set.clone();
            let on_change = self.on_change.clone();
            let syncing = self.syncing.clone();
            move |toggles| {
                if syncing.get() {
                    return;
                }
                let orientation = match toggles.active_name().as_deref() {
                    Some("landscape") => PageOrientationV1::Landscape,
                    Some("portrait") => PageOrientationV1::Portrait,
                    _ => return,
                };
                update_selected_page_set(&selected_page_set, "page orientation change", &on_change, |page_set| {
                    page_set.setup.orientation = orientation;
                    sync_page_geometry(page_set);
                });
            }
        });

        self.custom_width_row.connect_value_notify({
            let selected_page_set = self.selected_page_set.clone();
            let on_change = self.on_change.clone();
            let syncing = self.syncing.clone();
            move |row| {
                if syncing.get() {
                    return;
                }
                let width = row.value();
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

        self.custom_height_row.connect_value_notify({
            let selected_page_set = self.selected_page_set.clone();
            let on_change = self.on_change.clone();
            let syncing = self.syncing.clone();
            move |row| {
                if syncing.get() {
                    return;
                }
                let height = row.value();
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

        self.unit_system_combo.connect_selected_notify({
            let panel = self.clone();
            move |combo| {
                if panel.syncing.get() {
                    return;
                }
                let new_unit_system = match combo.selected() {
                    0 => PageUnitSystemV1::UsCustomary,
                    1 => PageUnitSystemV1::Metric,
                    _ => return,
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
                    // A custom size is the width and height set for it, which the panel does not
                    // offer an orientation for, so one left from a standard size is cleared.
                    page_set.setup.orientation = PageOrientationV1::Portrait;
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
        let entries = page_size_combo_entries(unit_system);
        let ids: Vec<String> = entries.iter().map(|(id, _)| id.clone()).collect();
        if *self.page_size_ids.borrow() == ids {
            return;
        }
        let labels: Vec<&str> = entries.iter().map(|(_, label)| label.as_str()).collect();
        self.page_size_combo.set_model(Some(&gtk::StringList::new(&labels)));
        *self.page_size_ids.borrow_mut() = ids;
    }

    /// Synchronizes the controls from the current selected page set.
    fn sync_from_current_page_set(&self) {
        let current = self.selected_page_set.borrow().clone();
        self.set_page_set(current.as_ref());
    }

    /// Shows the units the custom size and the margins are measured in.
    fn update_unit_labels(&self, unit_system: PageUnitSystemV1) {
        let (short, long) = match unit_system {
            PageUnitSystemV1::Metric => ("mm", "millimeters"),
            PageUnitSystemV1::UsCustomary => ("in", "inches"),
        };
        self.custom_width_row.set_title(&format!("Width ({short})"));
        self.custom_height_row.set_title(&format!("Height ({short})"));
        self.margins_group.set_description(Some(&format!("Measured in {long}.")));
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
        crate::crash_reporting::report("page_set.borrowed", "change");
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

/// Returns the page-size list entries for one unit system in display order: Custom, then the
/// sizes of the current system, then the other system's, each from smallest to largest.
///
/// Every label already names its measurements and units, so the entries need no group headings.
fn page_size_combo_entries(unit_system: PageUnitSystemV1) -> Vec<(String, String)> {
    let (first_group, second_group) = match unit_system {
        PageUnitSystemV1::Metric => (METRIC_PAPER_SIZES, US_PAPER_SIZES),
        PageUnitSystemV1::UsCustomary => (US_PAPER_SIZES, METRIC_PAPER_SIZES),
    };
    let mut entries = vec![("custom".to_string(), "Custom".to_string())];
    entries.extend(
        first_group
            .iter()
            .chain(second_group)
            .map(|size| (page_size_combo_id(size), paper_size_display_label(size.clone()))),
    );
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Choosing Custom for a page that was on its side resets the orientation, and the page keeps
    /// the width and height it had.
    #[gtk::test]
    fn choosing_a_custom_size_resets_the_orientation_and_keeps_the_page_size() {
        let changes: Rc<RefCell<Vec<PageSetSummary>>> = Rc::new(RefCell::new(Vec::new()));
        let panel = {
            let changes = changes.clone();
            PageSetDetailsPanel::new(Rc::new(move |page_set| changes.borrow_mut().push(page_set)))
        };
        let mut page_set = crate::ui::workspace::page_layout::common::page_templates::build_new_page_set(
            crate::ui::workspace::page_layout::common::page_templates::NewPageSetRequestV1 {
                index: 0,
                name: "Poster".to_string(),
                setup: PageSetupV1 {
                    paper_size: PaperSizeV1::Tabloid,
                    orientation: PageOrientationV1::Landscape,
                    ..PageSetupV1::default()
                },
                with_template_content: false,
                query_name: String::new(),
                query_uuid: uuid::Uuid::nil(),
                query_result: None,
                assets: &Default::default(),
                attachments: &Default::default(),
                report_file_path: None,
            },
            &[],
        );
        page_set.page.width = 1224.0;
        page_set.page.height = 792.0;
        panel.set_page_set(Some(&page_set));
        panel.apply_page_size_selection("custom");

        let changed = changes.borrow().last().cloned().expect("the change was reported");
        assert!(matches!(changed.setup.paper_size, PaperSizeV1::Custom { .. }));
        assert_eq!(changed.setup.orientation, PageOrientationV1::Portrait);
        assert_eq!((changed.page.width, changed.page.height), (1224.0, 792.0), "the page is as wide as before");
    }

    /// Confirms that the page-size dropdown keeps the custom option first in US customary mode.
    #[test]
    fn page_size_combo_entries_start_with_custom_and_group_us_sizes_first_for_us_units() {
        let entries = page_size_combo_entries(PageUnitSystemV1::UsCustomary);
        assert_eq!(entries.first().map(|(id, _)| id.as_str()), Some("custom"));
        // Each group runs from the smallest size to the largest.
        let ids: Vec<&str> = entries.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(
            &ids[1..],
            [
                "paper:statement", "paper:executive", "paper:letter", "paper:legal", "paper:tabloid",
                "paper:a6", "paper:a5", "paper:b5", "paper:a4", "paper:b4", "paper:a3",
            ]
        );
        let metric = page_size_combo_entries(PageUnitSystemV1::Metric);
        assert_eq!(metric[1].0.as_str(), "paper:a6", "metric sizes come first for metric units");
        assert!(entries.iter().all(|(id, _)| !id.starts_with("header:")), "there are no group headings");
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
